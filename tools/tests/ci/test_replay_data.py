import lzma
import tarfile
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from io import BytesIO
from os import devnull, environ, pathsep
from pathlib import Path
from queue import SimpleQueue
from re import search
from sys import executable
from tarfile import TarInfo
from typing import Final, Literal, assert_never, final
lazy from collections.abc import Iterator

import pytest
from checks.runtime.process import ProcessResult, run
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Err, Ok
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.replay_data import (
    CACHE_FORMAT,
    INSTALLED,
    ROM_CIPHER,
    ROW_INDEX,
    ManifestDigest,
    Pins,
    encrypting,
)
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.process import streamed, timed
from sm_tools.shell.interfaces.ci import replay_data
from sm_tools.shell.interfaces.ci.replay_data import cipher_env, fetch, pack

ROM: Final = b"a test ROM, not the game"
PINS: Final = Pins(rom=sha256(ROM).hexdigest(), asset="")
LEAN: Final = ROOT / "crates/oracle_record/src/lean.rs"


@final
@record
class Layout:
    root: Path
    rom: Path
    destination: Path

    def packed(self, content: str = "a record") -> Path:
        source = self.root / content.replace(" ", "-")
        for part, text in (("cache", content), ("native", "a fixture")):
            (source / part / "nested").mkdir(parents=True)
            _ = (source / part / "nested" / "file.txt").write_text(text)
        _ = (source / "cache/nested" / ROW_INDEX).write_text(
            f"{CACHE_FORMAT}\n"
        )
        out = source / "out"
        pack(source, self.rom, out=out, pins=PINS)
        [asset] = out.iterdir()
        return asset

    def encrypted(
        self,
        members: OrderedSequence[TarInfo],
        *,
        content: bytes = b"x",
    ) -> Path:
        plain = self.root / "plain.tar.xz"
        with (
            lzma.open(plain, "wb") as xz,
            tarfile.open(fileobj=xz, mode="w") as archive,
        ):
            for member in members:
                data = (
                    content[: member.size].ljust(member.size, b"x")
                    if member.isfile()
                    else b""
                )
                archive.addfile(member, BytesIO(data) if data else None)
        asset = self.root / "asset.enc"
        command = encrypting(str(plain), str(asset))
        _ = streamed(
            *command,
            env=cipher_env(self.rom, PINS.rom),
            check=True,
        )
        return asset

    def fetch(self, asset: Path, sealed: Path | None = None) -> None:
        pins = Pins(rom=PINS.rom, asset=replay_data.sha256(asset))
        fetch(self.rom, self.destination, local=asset, sealed=sealed, pins=pins)

    def installs(self) -> Iterator[Path]:
        return (
            path
            for path in self.destination.parent.iterdir()
            if path.is_dir() and not path.is_symlink()
        )


def layout(tmp_path: Path) -> Layout:
    rom = tmp_path / "sm.smc"
    _ = rom.write_bytes(ROM)
    return Layout(
        root=tmp_path,
        rom=rom,
        destination=tmp_path / "installed" / "replay-data",
    )


FETCH: Final = """from pathlib import Path
from sm_tools.core.ci.replay_data import Pins
from sm_tools.shell.interfaces.ci.replay_data import fetch
from sys import addaudithook, argv
rom, destination, asset, sealed, rom_pin, asset_pin = argv[1:]
"""


@final
@record
class Fetch:
    pins: Pins | None = None
    sealed: Path | None = None
    variables: FrozenOrderedDict[str, str] | None = None
    before: str = ""


def fetched(layout: Layout, asset: Path, options: Fetch) -> ProcessResult:
    chosen = options.pins or Pins(rom=PINS.rom, asset=replay_data.sha256(asset))
    sealed = options.sealed
    return timed(
        executable,
        "-c",
        FETCH
        + options.before
        + """
fetch(Path(rom), Path(destination), local=Path(asset), sealed=Path(sealed) if sealed else None,
      pins=Pins(rom=rom_pin, asset=asset_pin))
""",
        str(layout.rom),
        str(layout.destination),
        str(asset),
        str(sealed) if sealed else "",
        chosen.rom,
        chosen.asset,
        timeout=15,
        env=FrozenOrderedDict.of({
            **environ,
            **(options.variables or FrozenOrderedDict()),
        }),
    )


def forbid_decrypting(root: Path) -> FrozenOrderedDict[str, str]:
    openssl = root / "openssl"
    _ = openssl.write_text(
        '#!/bin/sh\ntouch "$0.called"\nexit 93\n', encoding="utf-8"
    )
    openssl.chmod(0o755)
    return FrozenOrderedDict.of({
        "PATH": pathsep.join((str(root), environ.get("PATH", "")))
    })


def member(name: str, source: Path) -> TarInfo:
    with tarfile.open(fileobj=BytesIO(), mode="w") as archive:
        return archive.gettarinfo(str(source)).replace(name=name)


def test_good_asset_installs_its_trees(tmp_path: Path) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())
    installed = files.destination
    assert (installed / "cache/nested/file.txt").read_text() == "a record"
    assert (installed / "native/nested/file.txt").read_text() == "a fixture"
    assert installed.is_symlink()
    assert FrozenList.of(files.installs()) == (installed.resolve(),)


@pytest.mark.parametrize(
    "change",
    FrozenList("rom", "record", "native", "manifest", "rewritten-manifest"),
)
def test_verified_inputs_reject_a_changed_install(
    tmp_path: Path,
    change: Literal[
        "rom", "record", "native", "manifest", "rewritten-manifest"
    ],
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    installed = files.destination
    manifest = installed / replay_data.FILE_DIGESTS
    pins = Pins(
        rom=PINS.rom,
        asset=replay_data.sha256(asset),
        files=ManifestDigest(replay_data.sha256(manifest)),
    )
    assert replay_data.verified_inputs(installed, pins) is None

    tamper(install=installed, manifest=manifest, change=change)
    assert replay_data.verified_inputs(installed, pins)


def tamper(
    *,
    install: Path,
    manifest: Path,
    change: Literal[
        "rom", "record", "native", "manifest", "rewritten-manifest"
    ],
) -> None:
    match change:
        case "rom":
            _ = (install / "sm.smc").write_bytes(b"a changed ROM")
        case "record":
            _ = (install / "cache/nested/file.txt").write_text("changed")
        case "native":
            (install / "native/nested/file.txt").unlink()
        case "manifest":
            manifest.unlink()
        case "rewritten-manifest":
            _ = (install / "cache/nested/file.txt").write_text("changed")
            _ = manifest.write_text(
                replay_data.file_digests(install), encoding="utf-8"
            )
        case _:
            assert_never(change)


def test_pack_reports_the_canonical_manifest_pin(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    reported = FrozenOrderedDict.of_pairs(
        (name, value)
        for line in capsys.readouterr().out.splitlines()
        if (parts := line.split(maxsplit=1))
        for name, value in (parts,)
    )
    digest = reported.get("files")
    assert digest is not None
    pins = Pins(
        rom=PINS.rom,
        asset=replay_data.sha256(asset),
        files=ManifestDigest(digest),
    )
    fetch(files.rom, files.destination, local=asset, sealed=None, pins=pins)
    assert replay_data.verified_inputs(files.destination, pins) is None


SEAL_KEY: Final = FrozenOrderedDict.of({"SM_ROM_KEY": "a test key"})


def sealed_rom(files: Layout) -> Path:
    sealed = files.root / "payload.enc"
    seal = (*ROM_CIPHER, "-salt", "-in", str(files.rom))
    _ = streamed(*seal, "-out", str(sealed), env=SEAL_KEY, check=True)
    return sealed


def test_sealed_rom_is_decrypted_with_its_key_before_the_install(
    tmp_path: Path,
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    sealed = sealed_rom(files)
    files.rom.unlink()
    done = fetched(files, asset, Fetch(sealed=sealed, variables=SEAL_KEY))
    assert done.returncode == 0, done.stderr
    assert files.rom.read_bytes() == ROM
    installed = files.destination
    assert (installed / "cache/nested/file.txt").read_text() == "a record"


def test_wrong_rom_is_refused_before_any_key_use(tmp_path: Path) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    _ = files.rom.write_bytes(b"another ROM")
    done = fetched(files, asset, Fetch(variables=forbid_decrypting(tmp_path)))
    assert done.returncode == 1
    assert not (tmp_path / "openssl.called").exists()
    assert not files.destination.exists()


def test_wrong_asset_is_refused_before_decrypting(tmp_path: Path) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    done = fetched(
        files, asset, Fetch(pins=PINS, variables=forbid_decrypting(tmp_path))
    )
    assert done.returncode == 1
    assert not (tmp_path / "openssl.called").exists()
    assert not files.destination.exists()


def test_unsafe_members_are_refused(tmp_path: Path) -> None:
    files = layout(tmp_path)
    plain = tmp_path / "plain"
    _ = plain.write_bytes(b"x")
    link = tmp_path / "link"
    link.symlink_to(plain.name)
    unsafe = (
        member("cache/../../escaped", plain),
        member("/escaped", plain),
        member("cache/link", link),
        member("native/device", Path(devnull)),
    )
    for refused in unsafe:
        asset = files.encrypted(
            FrozenList(
                member("cache", tmp_path),
                member("cache/file", plain),
                refused,
            )
        )
        with pytest.raises(SystemExit):
            files.fetch(asset)
        assert not files.destination.exists()
        assert not FrozenList.of(files.installs())


def test_failed_extract_leaves_no_destination(tmp_path: Path) -> None:
    files = layout(tmp_path)
    plain = tmp_path / "plain"
    _ = plain.write_bytes(b"x")
    asset = files.encrypted(
        FrozenList(
            member("cache", plain),
            member("cache/file", plain),
        )
    )
    with pytest.raises(NotADirectoryError):
        files.fetch(asset)
    assert not files.destination.exists()
    assert not FrozenList.of(files.installs())


def test_check_reads_the_install_through_the_symlink(tmp_path: Path) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    pins = Pins(rom=PINS.rom, asset=replay_data.sha256(asset))
    files.fetch(asset)
    assert files.destination.is_symlink()
    assert replay_data.check(files.destination, pins) == 0
    files.fetch(files.packed("a new record"))
    assert replay_data.check(files.destination, pins) == 3


def test_a_fetch_over_an_install_swaps_the_symlink_and_keeps_the_old_one(
    tmp_path: Path,
) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())
    old = files.destination.resolve()
    served = files.destination / "cache/nested/file.txt"
    audit = """
def observe(event, arguments):
    if event == "os.rename" and arguments[1] == destination:
        print("before publish", (Path(destination) / "cache/nested/file.txt").read_text())
addaudithook(observe)
"""
    done = fetched(files, files.packed("a new record"), Fetch(before=audit))
    assert done.returncode == 0, done.stderr
    assert done.stdout.splitlines().count("before publish a record") == 1
    assert served.read_text() == "a new record"
    assert (old / "cache/nested/file.txt").read_text() == "a record"
    files.fetch(files.packed("a third record"))
    assert not old.exists()
    installed = FrozenList.of(files.installs())
    assert len(installed) == 2


def test_two_fetches_at_once_both_end_with_a_valid_install(
    tmp_path: Path,
) -> None:
    files = layout(tmp_path)
    first, second = files.packed(), files.packed("a second record")
    files.destination.parent.mkdir()
    audit = """
from concurrent.futures import ThreadPoolExecutor
from contextvars import ContextVar
from fcntl import LOCK_EX, LOCK_NB, flock
from threading import Event
from sm_tools.shell.interfaces.ci.replay_data import LOCK_FILE
lock = Path(destination).with_name(LOCK_FILE)
first_locked = Event()
second_opened = Event()
allow_publish = Event()
deadline = 5
request = ContextVar("request", default="")

def block_first(event, arguments):
    if (request.get() == "first" and event == "tempfile.mkdtemp"
            and Path(arguments[0]).parent == Path(destination).parent):
        first_locked.set()
        assert allow_publish.wait(deadline), "second fetch did not reach the lock"
    if request.get() == "second" and event == "open" and arguments[0] == str(lock):
        second_opened.set()

def install(path, pin):
    fetch(Path(rom), Path(destination), local=path, sealed=None, pins=Pins(rom=rom_pin, asset=pin))

def on_thread(name, path, pin):
    with request.set(name):
        install(path, pin)

addaudithook(block_first)
with ThreadPoolExecutor(2) as pool:
    older = pool.submit(on_thread, "first", Path(FIRST), FIRST_PIN)
    try:
        assert first_locked.wait(deadline), "first fetch did not acquire the lock"
        newer = pool.submit(on_thread, "second", Path(asset), asset_pin)
        assert second_opened.wait(deadline), "second fetch did not open the lock"
        with lock.open("a") as held:
            try:
                flock(held, LOCK_EX | LOCK_NB)
            except BlockingIOError:
                pass
            else:
                raise AssertionError("first fetch left its worktree unlocked")
    finally:
        allow_publish.set()
    older.result(deadline)
    newer.result(deadline)
raise SystemExit(0)
"""
    script = (
        f"FIRST = {str(first)!r}\nFIRST_PIN = {replay_data.sha256(first)!r}\n"
        + audit
    )
    done = fetched(files, second, Fetch(before=script))
    assert done.returncode == 0, done.stderr
    newest = Pins(rom=PINS.rom, asset=replay_data.sha256(second))
    assert replay_data.check(files.destination, newest) == 0
    served = files.destination / "cache/nested/file.txt"
    assert served.read_text() == "a second record"


def test_a_sealed_fetch_waits_for_the_active_replay_reader(
    tmp_path: Path,
) -> None:
    files = layout(tmp_path)
    old_asset = files.packed()
    files.fetch(old_asset)
    previous = files.destination.resolve()
    new_asset = files.packed("a second record")
    sealed = sealed_rom(files)
    _ = files.rom.write_bytes(b"source before publication")
    audit = f"""OLD_PIN = {replay_data.sha256(old_asset)!r}
from concurrent.futures import ThreadPoolExecutor
from fcntl import LOCK_EX, LOCK_NB, flock
from os import environ
from threading import Event, current_thread
from sm_tools.shell.interfaces.ci.replay_data import LOCK_FILE, supplied

link = Path(destination)
source = Path(rom)
lock = link.with_name(LOCK_FILE)
stable = link.resolve()
attempted = Event()
allow_lock = Event()
reader = current_thread()

def observe_lock(event, arguments):
    if current_thread() != reader and event == "open" and arguments[0] == str(lock):
        attempted.set()
        assert allow_lock.wait(5), "the reader did not check its lease"

addaudithook(observe_lock)
with ThreadPoolExecutor(1) as pool:
    def replay(environment):
        written = pool.submit(fetch, source, link, local=Path(asset), sealed=Path(sealed),
                              pins=Pins(rom=rom_pin, asset=asset_pin))
        assert attempted.wait(5), "the writer did not attempt to take the lock"
        try:
            with lock.open("a+b") as held:
                try:
                    flock(held, LOCK_EX | LOCK_NB)
                except BlockingIOError:
                    pass
                else:
                    raise AssertionError("the replay reader held no shared lock")
        finally:
            allow_lock.set()
        assert not written.done()
        assert Path(environment["SM_ROM"]) == stable / "sm.smc"
        assert source.read_bytes() == b"source before publication"
        assert link.resolve() == stable
        assert environ.get("SM_ROM") != environment["SM_ROM"]
        return written

    installed = None
    def read(environment):
        global installed
        installed = replay(environment)
        return 0

    assert supplied(read, Pins(rom=rom_pin, asset=OLD_PIN), destination=link) == 0
    assert installed is not None
    installed.result(5)
raise SystemExit(0)
"""
    done = fetched(
        files, new_asset, Fetch(sealed=sealed, variables=SEAL_KEY, before=audit)
    )
    assert done.returncode == 0, done.stderr
    assert files.rom.read_bytes() == ROM
    assert (previous / "sm.smc").read_bytes() == ROM
    assert (
        files.destination / "cache/nested/file.txt"
    ).read_text() == "a second record"


def test_setup_and_check_default_to_the_runners_installation(
    tmp_path: Path,
) -> None:
    fetch = replay_data.arguments(FrozenList("fetch"))
    assert isinstance(fetch, replay_data.Fetch)
    assert fetch.rom == Path("rom/sm.smc")
    assert fetch.destination == replay_data.installed()
    check = replay_data.arguments(FrozenList("check"))
    assert isinstance(check, replay_data.Check)
    assert check.destination == fetch.destination
    custom = replay_data.arguments(
        FrozenList("fetch", "other.smc", str(tmp_path))
    )
    assert isinstance(custom, replay_data.Fetch)
    assert (custom.rom, custom.destination) == (Path("other.smc"), tmp_path)
    explicit = replay_data.arguments(FrozenList("check", str(tmp_path)))
    assert isinstance(explicit, replay_data.Check)
    assert explicit.destination == tmp_path


def test_fetch_refuses_a_third_positional_argument() -> None:
    given = FrozenList("fetch", "rom.smc", "installation", "extra")
    with pytest.raises(SystemExit) as stopped:
        _ = replay_data.arguments(given)
    assert stopped.value.code == 2


def test_a_new_pin_or_cache_format_makes_an_install_stale(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    for pins in (
        Pins(rom=PINS.rom, asset="f" * 64),
        Pins(
            rom=PINS.rom,
            asset=replay_data.sha256(asset),
            cache="# another cache format",
        ),
    ):
        assert replay_data.check(files.destination, pins) == 3
    out = capsys.readouterr().out
    assert f"replay-data fetch rom/sm.smc {files.destination}" in out


def test_an_unstamped_install_is_stale(tmp_path: Path) -> None:
    files = layout(tmp_path)
    (files.destination / "cache").mkdir(parents=True)
    assert (
        replay_data.check(files.destination, Pins(rom=PINS.rom, asset="a" * 64))
        == 3
    )


def test_an_asset_in_another_cache_format_is_not_installed(
    tmp_path: Path,
) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())
    installed = files.destination.resolve()
    head = b"# sm-decomp record cache lean 2\n"
    index = TarInfo("cache/row/lean.txt")
    index.size = len(head)
    asset = files.encrypted(
        FrozenList(index),
        content=head,
    )
    with pytest.raises(SystemExit, match="record cache is not in the format"):
        files.fetch(asset)
    assert FrozenList.of(files.installs()) == (installed,)


@pytest.mark.parametrize(
    "version", FrozenList("1", "2", ""), ids=("lean-1", "lean-2", "missing")
)
def test_pack_refuses_retired_or_missing_cache_indexes(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    version: str,
) -> None:
    files = layout(tmp_path)
    source = tmp_path / "source"
    row = source / "cache/row"
    row.mkdir(parents=True)
    (source / "native").mkdir()
    if version:
        _ = (row / ROW_INDEX).write_text(
            f"# sm-decomp record cache lean {version}\n"
        )
    out = tmp_path / "out"
    with pytest.raises(SystemExit, match="record cache"):
        pack(source, files.rom, out=out, pins=PINS)
    assert not FrozenList.of(out.iterdir())
    assert not capsys.readouterr().out


def test_the_cache_format_pin_is_the_record_cache_format() -> None:
    found = search(r'LEAN_HEAD: &str = "([^"]+)"', LEAN.read_text())
    assert found
    assert found.group(1) == CACHE_FORMAT
    assert PINS.cache == CACHE_FORMAT


def test_an_install_keeps_its_own_verified_rom(tmp_path: Path) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    installed_rom = files.destination / "sm.smc"
    assert installed_rom.is_file()
    assert not installed_rom.is_symlink()
    _ = files.rom.write_bytes(b"an altered source ROM")
    assert installed_rom.read_bytes() == ROM
    pins = Pins(rom=PINS.rom, asset=replay_data.sha256(asset))
    assert replay_data.verified_inputs(files.destination, pins) is None


def test_the_runner_reads_the_witness_environment_from_the_install(
    tmp_path: Path,
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    receipts = tmp_path / "receipts"
    pins = Pins(rom=PINS.rom, asset=replay_data.sha256(asset))
    found = replay_data.witnessed(receipts, pins, destination=files.destination)
    assert isinstance(found, Ok)
    env = found.value
    assert env.get("SM_CACHE") == str(files.destination.resolve() / "cache")
    assert env.get("SM_LOCK") == str(ROOT / "scenarios/locks/lsnes.toml")
    assert env.get("SM_TOUCH_RECEIPT") == str(
        receipts / "sm_touch_receipt.toml"
    )
    assert isinstance(
        replay_data.witnessed(receipts, PINS, destination=files.destination),
        Err,
    )
    (files.destination / "sm.smc").unlink()
    assert isinstance(
        replay_data.witnessed(receipts, pins, destination=files.destination),
        Err,
    )


def read_install(
    files: Layout,
    *,
    started: SimpleQueue[None],
    released: SimpleQueue[None],
) -> int:
    asset = files.packed()
    files.fetch(asset)
    pins = Pins(rom=PINS.rom, asset=replay_data.sha256(asset))
    install = files.destination.resolve()

    def command(environment: OrderedMapping[str, str]) -> int:
        started.put(None)
        released.get(timeout=5)
        assert environment.get("SM_ROM") == str(install / "sm.smc")
        assert environment.get("SM_CACHE") == str(install / "cache")
        return 0

    return replay_data.supplied(command, pins, destination=files.destination)


def test_parallel_readers_receive_only_their_own_install(
    tmp_path: Path,
) -> None:
    ambient = (environ.get("SM_ROM"), environ.get("SM_CACHE"))
    started, released = SimpleQueue[None](), SimpleQueue[None]()
    roots = (tmp_path / "first", tmp_path / "second")
    for root in roots:
        root.mkdir()
    with ThreadPoolExecutor(max_workers=2) as pool:
        readers = FrozenList.of(
            pool.submit(
                read_install, layout(root), started=started, released=released
            )
            for root in roots
        )
        for _ in readers:
            started.get(timeout=10)
        assert (environ.get("SM_ROM"), environ.get("SM_CACHE")) == ambient
        for _ in readers:
            released.put(None)
        assert FrozenList.of(
            reader.result(timeout=5) for reader in readers
        ) == (
            0,
            0,
        )


def test_the_runner_refuses_a_stale_install_without_running(
    tmp_path: Path,
    capfd: pytest.CaptureFixture[str],
) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())

    def command(_environment: OrderedMapping[str, str]) -> int:
        message = "the runner ran its command"
        raise AssertionError(message)

    _ = capfd.readouterr()
    assert (
        replay_data.supplied(command, PINS, destination=files.destination) == 3
    )
    out = capfd.readouterr().out
    assert "is not stamped" in out
    command_line = f"replay-data fetch rom/sm.smc {files.destination}"
    assert command_line in out
    assert (
        replay_data.supplied(
            command, PINS, destination=files.destination, verify=True
        )
        == 3
    )
    assert command_line in capfd.readouterr().err


def test_the_runner_reads_the_install_it_checked(
    tmp_path: Path,
    capfd: pytest.CaptureFixture[str],
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    checked = files.destination.resolve()
    next_install = checked.with_name("another-install")
    next_install.mkdir()
    _ = capfd.readouterr()
    pins = Pins(rom=PINS.rom, asset=replay_data.sha256(asset))
    probe = f"""
from pathlib import Path
from sys import addaudithook
from sm_tools.core.ci.replay_data import Pins
from sm_tools.shell.interfaces.ci.replay_data import witnessed
from std.result import Ok

destination = Path({str(files.destination)!r})
stamp = {str(checked / INSTALLED)!r}
link = destination.with_suffix(".new")

def switch_on_stamp_open(event, arguments):
    if event == "open" and arguments[0] == stamp:
        link.symlink_to({next_install.name!r})
        link.replace(destination)

addaudithook(switch_on_stamp_open)
found = witnessed(Path({str(tmp_path / "receipts")!r}), {pins!r}, destination=destination)
assert isinstance(found, Ok), found
print(found.value.get("SM_CACHE"))
"""
    done = run(executable, "-c", probe)
    assert done.returncode == 0, done.stderr
    assert done.stdout.strip() == str(checked / "cache")
    assert files.destination.resolve() == next_install


def test_an_unreadable_stamp_is_stale(tmp_path: Path) -> None:
    files = layout(tmp_path)
    files.destination.mkdir(parents=True)
    _ = (files.destination / INSTALLED).write_bytes(b"\xff")
    assert replay_data.check(files.destination, PINS) == 3
