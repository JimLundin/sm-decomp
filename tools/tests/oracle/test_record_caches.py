from concurrent.futures import Future, ThreadPoolExecutor, wait
from hashlib import sha256
from io import StringIO
from itertools import accumulate
from struct import pack
from sys import executable
from typing import Final, final
lazy from collections.abc import Iterator
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict
from std.record import amend, record, to
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.shell.interfaces.oracle.record_caches import (
    AMBIENT,
    batch,
    cache_reader,
)

STUB: Final = f"""#!{executable}
import os, shutil, sys, time
from pathlib import Path

arguments = sys.argv[1:]
if arguments[0] != "corpus" or arguments[2] != os.environ["SM_LOCK"] or not Path(arguments[3], "pads").is_dir():
    sys.exit(1)
options = dict(zip(arguments[4::2], arguments[5::2]))
if set(options) - {{"--only", "--cache", "--watch-pcs"}}:
    sys.exit(2)
row, cache = options["--only"], Path(options["--cache"])
fixtures = Path(os.environ["FIXTURES"])
with open(os.environ["CALLS"], "a") as calls:
    calls.write(row + "\\n")


def reaches(ready, attempts=250):
    for _ in range(attempts):
        if ready():
            return True
        time.sleep(0.02)
    return ready()


if os.environ.get("HOLD_ORACLE") == "1":
    (fixtures / "held").touch()
    if not reaches(lambda: (fixtures / "release").is_file()):
        sys.exit(1)
if row == "first":
    third = Path(os.environ["FINAL_CACHE"], "third", "lean.txt")
    if not reaches(lambda: not (fixtures / "await-third").is_file() or third.is_file(), 100):
        sys.exit(1)
if row == "failed":
    sys.exit(1)
(cache / row).mkdir(parents=True, exist_ok=True)
shutil.copy(fixtures / "lean.bin", cache / row / "lean.bin")
index = (fixtures / "lean.txt").read_text().replace("\\nrow fixture\\n", f"\\nrow {{row}}\\n")
(cache / row / "lean.txt").write_text(index)
interrupt = fixtures / "interrupt"
if interrupt.is_file():
    with open(cache / row / "lean.bin", "r+b") as records:
        records.truncate(1)
    sys.exit(0 if interrupt.read_text() == "success" else 1)
if "--watch-pcs" in options:
    addresses = [int(pc.lstrip("$").replace(":", ""), 16) for pc in options["--watch-pcs"].split(",")]
    (cache / row / "hits.txt").write_text(
        "# watched " + ",".join(f"{{pc:06x}}" for pc in addresses) + "\\n# frame pc line dot peek\\n")
"""
POLLS: Final = 250
POLL_SECONDS: Final = 0.02
WAIT_SECONDS: Final = 10
NO_OVERRIDES: Final = FrozenOrderedDict[str, str]()


def digest(data: bytes) -> str:
    return sha256(data).hexdigest()


def lean_record() -> bytes:
    core = pack("<4sBQIH BIBc", b"SMFR", 3, 0, 0, 0, 1, 0, 0, b"S")
    cpu = bytes(15) + b"N"
    memories = bytes(5 * 4)
    ppu = bytes(153)
    events = bytes(4 + 4)
    frame = core + cpu + memories + ppu + events
    return pack("<4sBcI", b"SMFL", 2, b"W", len(frame)) + frame + memories


@pytest.fixture(scope="module")
def checker_override(tmp_path_factory: pytest.TempPathFactory) -> str:
    [checker] = cache_reader(FrozenOrderedDict.of({**AMBIENT, "SM_TOOLS": ""}))
    override = tmp_path_factory.mktemp("cache-reader") / "tools"
    _ = override.write_text(
        f"""#!{executable}
import os, sys

if sys.argv[1] != "cache-check":
    raise SystemExit(1)
os.execv({checker!r}, [{checker!r}, *sys.argv[2:]])
"""
    )
    override.chmod(0o755)
    return str(override)


@final
@record
class Paths:
    root: Path

    @property
    def bundle(self) -> Path:
        return self.root / "bundle"

    @property
    def state(self) -> Path:
        return self.bundle / "seeds" / "capture" / "0001.lss"

    @property
    def fixtures(self) -> Path:
        return self.root / "fixtures"

    @property
    def cache(self) -> Path:
        return self.root / "cache"

    @property
    def rom(self) -> Path:
        return self.root / "rom"

    @property
    def calls(self) -> Path:
        return self.root / "calls"

    @property
    def stub(self) -> Path:
        return self.root / "oracle"

    @property
    def lock(self) -> Path:
        return self.root / "lock.toml"

    @property
    def lsnes(self) -> Path:
        return self.root / "lsnes"


@final
@record
class Rig:
    paths: Paths
    checker_override: str
    server: str = digest(b"")
    pads: bytes = b"synthetic pad"
    records: bytes = lean_record()

    def called(self) -> FrozenList[str]:
        return FrozenList.of(self.paths.calls.read_text().splitlines())

    def write_inputs(self, rows: OrderedSequence[str]) -> None:
        state = digest(self.paths.state.read_bytes())
        _ = self.paths.lock.write_text(
            (
                'format = 2\noracle = { emulator = "synthetic", '
                f'version = "test", server = "{self.server}", fixes = [] }}\n'
            )
            + "".join(
                f"""
[[row]]
id = "{row}"
start = "capture:1"
seed_record = "{state}"
pads = "{digest(self.pads)}"
frames = 1
"""
                for row in rows
            )
        )
        index = (
            "# sm-decomp record cache lean 3\nrow fixture\n"
            f"seed_record {state}\nseed_words -\n"
            f"pads {digest(self.pads)}\nframes 1\n"
            f"lsnes {digest(self.paths.lsnes.read_bytes())}\n"
            f"server {self.server}\n"
            f"# frame offset length cut\n0 0 {len(self.records)} V\n"
        )
        _ = (self.paths.fixtures / "lean.txt").write_text(index)

    def add_pad(self, row: str) -> None:
        _ = (self.paths.bundle / "pads" / f"{row}.pads").write_bytes(self.pads)

    def environment(
        self,
        watches: str,
        env: OrderedMapping[str, str],
    ) -> FrozenOrderedDict[str, str]:
        return FrozenOrderedDict.of({
            **AMBIENT,
            "ORACLE": str(self.paths.stub),
            "CALLS": str(self.paths.calls),
            "WATCH_PCS": watches,
            "SM_LOCK": str(self.paths.lock),
            "SM_TOOLS": self.checker_override,
            "SM_LSNES": str(self.paths.lsnes),
            "FIXTURES": str(self.paths.fixtures),
            "FINAL_CACHE": str(self.paths.cache),
            **env,
        })

    def arguments(self, jobs: int) -> FrozenList[str]:
        return FrozenList(
            "-",
            str(self.paths.bundle),
            str(self.paths.rom),
            str(self.paths.cache),
            str(jobs),
        )

    def run_batch(
        self,
        *rows: str,
        watches: str = "",
        jobs: int = 2,
        env: OrderedMapping[str, str] = NO_OVERRIDES,
    ) -> int:
        self.write_inputs(FrozenList.of(rows))
        stream = StringIO("\n".join(rows))
        return batch(
            self.arguments(jobs),
            stdin=stream,
            environment=self.environment(watches, env),
        )

    def assert_recorded(self, *rows: str, watches: str = "") -> None:
        assert self.run_batch(*rows, watches=watches) == 0


@pytest.fixture
def rig(tmp_path: Path, checker_override: str) -> Rig:
    made = Rig(paths=Paths(root=tmp_path), checker_override=checker_override)
    (made.paths.bundle / "pads").mkdir(parents=True)
    made.paths.state.parent.mkdir(parents=True)
    _ = made.paths.state.write_bytes(b"synthetic seed")
    made.paths.fixtures.mkdir()
    _ = (made.paths.fixtures / "lean.bin").write_bytes(made.records)
    made.paths.rom.touch()
    made.paths.calls.touch()
    _ = made.paths.stub.write_text(STUB)
    made.paths.stub.chmod(0o755)
    _ = made.paths.lsnes.write_text("synthetic lsnes\n")
    made.paths.lsnes.chmod(0o755)
    return made


def test_missing_pad_fails_batch_and_other_rows_finish(rig: Rig) -> None:
    rig.add_pad("first")
    assert rig.run_batch("missing", "first") != 0
    assert (rig.paths.cache / "first" / "lean.txt").is_file()


def test_failed_last_worker_fails_batch(rig: Rig) -> None:
    rig.add_pad("first")
    rig.add_pad("failed")
    assert rig.run_batch("first", "failed", jobs=8) != 0
    assert (rig.paths.cache / "first" / "lean.txt").is_file()
    assert sorted(rig.called()) == ["failed", "first"]


def test_worker_can_start_when_a_later_worker_finishes_first(rig: Rig) -> None:
    for row in ("first", "second", "third"):
        rig.add_pad(row)
    (rig.paths.fixtures / "await-third").touch()
    rig.assert_recorded("first", "second", "third")
    assert sorted(rig.called()) == ["first", "second", "third"]


def test_warm_reuse_requires_records_and_requested_watches(rig: Rig) -> None:
    rig.add_pad("warm")
    directory = rig.paths.cache / "warm"
    rig.assert_recorded("warm")
    (directory / "lean.bin").unlink()
    rig.assert_recorded("warm")
    rig.assert_recorded("warm", watches="$00:80AA")
    _ = (directory / "hits.txt").write_text("# watched 0080aa\n")
    rig.assert_recorded("warm", watches="828080")
    rig.assert_recorded("warm", watches="82:8080,$+00:80AA")
    assert (
        rig.run_batch(
            "warm",
            watches="82:8080",
            env=FrozenOrderedDict.of({"SM_TOOLS": ""}),
        )
        == 0
    )
    assert rig.called() == ("warm",) * 4


def test_truncated_and_stale_caches_are_regenerated(rig: Rig) -> None:
    rig.add_pad("stale")
    directory = rig.paths.cache / "stale"
    rig.assert_recorded("stale")
    index = directory / "lean.txt"
    kept, *_ = index.read_text().rsplit("\n", 2)
    _ = index.write_text(kept + "\n")
    rig.assert_recorded("stale")
    records = directory / "lean.bin"
    _ = records.write_bytes(rig.records[:-1])
    rig.assert_recorded("stale")
    _ = records.write_bytes(b"X" + rig.records[1:])
    rig.assert_recorded("stale")
    _ = rig.paths.state.write_bytes(b"new synthetic seed")
    rig.assert_recorded("stale")
    rig.assert_recorded("stale")
    assert rig.called() == ("stale",) * 5


def test_cache_reader_refuses_retired_wire_versions_and_tags(rig: Rig) -> None:
    row = "retired"
    rig.add_pad(row)
    rig.assert_recorded(row)
    directory = rig.paths.cache / row
    index = directory / "lean.txt"
    current = index.read_text()
    _ = index.write_text(current.replace("lean 3", "lean 2"))
    rig.assert_recorded(row)

    records = directory / "lean.bin"
    retired = FrozenOrderedDict.of({
        "SMFL version": (4, 1),
        "whole-memory tag": (5, 0),
        "SMFR version": (14, 2),
        "scan tag": (35, 0),
        "CPU mode": (51, 0),
    })
    for offset, old in retired.values():
        obsolete = (
            rig.records[:offset] + bytes((old,)) + rig.records[offset + 1 :]
        )
        _ = records.write_bytes(obsolete)
        rig.assert_recorded(row)
    assert rig.called() == (row,) * 7


def test_a_cache_from_another_lsnes_or_server_is_regenerated(rig: Rig) -> None:
    rig.add_pad("drift")
    rig.assert_recorded("drift")
    _ = rig.paths.lsnes.write_text("another synthetic lsnes\n")
    rig.assert_recorded("drift")
    amend(rig, to(Rig, server=digest(b"another server"))).assert_recorded(
        "drift"
    )
    assert rig.called() == ("drift",) * 3


def test_unusable_checker_or_lock_preserves_warm_row(rig: Rig) -> None:
    rig.add_pad("warm")
    rig.assert_recorded("warm")
    index = rig.paths.cache / "warm" / "lean.txt"
    original = index.read_bytes()
    old_tools = rig.paths.root / "old-tools"
    _ = old_tools.write_text(f"#!{executable}\nraise SystemExit(1)\n")
    old_tools.chmod(0o755)
    malformed_lock = rig.paths.root / "malformed.toml"
    _ = malformed_lock.write_text("invalid")
    for change in (
        FrozenOrderedDict.of({"SM_TOOLS": str(old_tools)}),
        FrozenOrderedDict.of({"SM_TOOLS": "true"}),
        FrozenOrderedDict.of({"SM_LOCK": str(malformed_lock)}),
        FrozenOrderedDict.of({"SM_LOCK": str(rig.paths.root / "missing.toml")}),
    ):
        assert rig.run_batch("warm", env=change) != 0, change
        assert index.read_bytes() == original
    assert rig.called() == ("warm",)


def wait_for(signal: Path, running: Future[int]) -> None:
    for _ in range(POLLS):
        if signal.exists():
            return
        _ = wait((running,), timeout=POLL_SECONDS)
    pytest.fail(f"worker did not reach {signal.name}")


def printed(
    running: Future[int],
    capsys: pytest.CaptureFixture[str],
) -> Iterator[str]:
    for _ in range(POLLS):
        yield capsys.readouterr().out
        _ = wait((running,), timeout=POLL_SECONDS)


def first_line(running: Future[int], capsys: pytest.CaptureFixture[str]) -> str:
    seen = next(
        (text for text in accumulate(printed(running, capsys)) if "\n" in text),
        "",
    )
    lines = seen.splitlines(keepends=True)
    return next(iter(lines), "")


def test_parallel_requests_keep_both_watch_sets(
    rig: Rig,
    capsys: pytest.CaptureFixture[str],
) -> None:
    rig.add_pad("warm")
    rig.write_inputs(FrozenList("warm"))

    def started(
        pool: ThreadPoolExecutor,
        watches: str,
        *,
        held: bool,
    ) -> Future[int]:
        hold = FrozenOrderedDict.of({"HOLD_ORACLE": "1" if held else ""})
        return pool.submit(
            batch,
            rig.arguments(2),
            stdin=StringIO("warm\n"),
            environment=rig.environment(watches, hold),
        )

    with ThreadPoolExecutor(max_workers=2) as pool:
        first = started(pool, "0080aa", held=True)
        try:
            wait_for(rig.paths.fixtures / "held", first)
            second = started(pool, "828080", held=False)
            line = first_line(second, capsys)
            assert line == "warm waits for another recorder\n"
            assert rig.called() == ("warm",)
        finally:
            (rig.paths.fixtures / "release").touch()
        assert first.result(timeout=WAIT_SECONDS) == 0
        assert second.result(timeout=WAIT_SECONDS) == 0

    rig.assert_recorded("warm", watches="0080aa,828080")
    assert rig.called() == ("warm", "warm")


def contents(folder: Path) -> OrderedMapping[str, bytes]:
    return FrozenOrderedDict.of_pairs(
        (file.name, file.read_bytes()) for file in folder.iterdir()
    )


def test_failed_watch_refresh_preserves_previous_cache(rig: Rig) -> None:
    rig.add_pad("warm")
    rig.assert_recorded("warm")
    row = rig.paths.cache / "warm"
    original = contents(row)
    (rig.paths.fixtures / "interrupt").touch()
    assert rig.run_batch("warm", watches="828080") != 0
    assert contents(row) == original
    rig.assert_recorded("warm")
    assert rig.called() == ("warm", "warm")


def test_corrupt_output_fails_even_when_oracle_returns_success(
    rig: Rig,
) -> None:
    rig.add_pad("corrupt")
    _ = (rig.paths.fixtures / "interrupt").write_text("success")
    assert rig.run_batch("corrupt") != 0
    assert not (rig.paths.cache / "corrupt" / "lean.txt").exists()


def test_interrupted_publication_is_not_reused(rig: Rig) -> None:
    rig.add_pad("interrupted")
    marker = rig.paths.fixtures / "interrupt"
    marker.touch()
    assert rig.run_batch("interrupted") != 0
    assert not (rig.paths.cache / "interrupted" / "lean.txt").exists()
    marker.unlink()
    rig.assert_recorded("interrupted")
    rig.assert_recorded("interrupted")
    assert rig.called() == ("interrupted",) * 2
