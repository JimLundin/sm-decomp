from hashlib import sha256
from pathlib import Path
from typing import Final
from zipfile import ZipFile

import pytest
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSequence,
)
from std.record import amend, to
from std.result import Err, Ok

from sm_tools.core.oracle.raw_record import HEADER, MEMORY_END, WRAM
from sm_tools.core.oracle.relock import (
    Cut,
    IndexedSeed,
    TableSeed,
    Verdict,
    indexed_seeds,
    plan_order,
    rung_for,
    window_order,
)
from sm_tools.shell.interfaces.oracle import relock
from sm_tools.shell.interfaces.oracle.relock import Relock
from tests.oracle.raw_packets import APU, PPU, patched, record

CUT: Final = Cut(
    movie="any",
    rung=0,
    capture="any-boundary",
    index=1,
    room="DF45",
    frame=8538,
)
WITH_COUNTER: Final = TableSeed(room="DF45", movie_frame=8538, nmi=7839)
WITHOUT_COUNTER: Final = TableSeed(room="DF45", movie_frame=8538, nmi=None)


def job(tmp_path: Path, seed: TableSeed = WITH_COUNTER) -> Relock:
    (tmp_path / "out/any-boundary").mkdir(parents=True, exist_ok=True)
    _ = (tmp_path / "out/any-boundary/0001.lss").write_bytes(b"state")
    plan = tmp_path / "plan"
    _ = plan.write_text("cut any 0 any-boundary 1 DF45 8538\n")
    return Relock(
        plan=plan,
        out=tmp_path / "out",
        logs=tmp_path / "logs",
        windows=FrozenOrderedSet[str](),
        environment=FrozenOrderedDict.of({
            "CAPTURES": str(tmp_path / "captures"),
            "ORACLE": "fake-oracle",
            "ROM": "synthetic",
            "INPUTS": str(tmp_path),
            "STAGGER": "0",
        }),
        tables=FrozenOrderedDict.of({
            "any-boundary": FrozenOrderedDict.of({1: seed})
        }),
    )


def check(
    tmp_path: Path,
    data: bytes,
    seed: TableSeed = WITH_COUNTER,
) -> Verdict:
    checker = job(tmp_path, seed)
    _ = (tmp_path / "out/any-boundary/0001.record").write_bytes(data)
    return checker.check_cut(CUT)


def capture(tmp_path: Path, data: bytes) -> None:
    folder = tmp_path / "captures/target/seeds/any-boundary"
    folder.mkdir(parents=True, exist_ok=True)
    _ = (folder / "0001-DF45-wram.bin").write_bytes(data)


def outcome(verdict: Verdict) -> tuple[bool, bool]:
    return verdict.passed, verdict.compared


def test_a_window_holds_its_captures_together_in_frame_order() -> None:
    lines = FrozenList(
        "skip 100-x 3 no-lsnes-movie",
        "cut any 9000 any-boundary 10 DF8D 12793",
        "cut any 900 any-boundary 2 DF8D 8950",
        "cut any 9000 any-boundary 4 DF45 9500",
        "derive scenario-a 5 any 5 --word 09C2=0001",
    )
    assert sorted(lines, key=plan_order) == [
        "cut any 900 any-boundary 2 DF8D 8950",
        "cut any 9000 any-boundary 4 DF45 9500",
        "cut any 9000 any-boundary 10 DF8D 12793",
        "derive scenario-a 5 any 5 --word 09C2=0001",
        "skip 100-x 3 no-lsnes-movie",
    ]


def test_a_capture_starts_from_the_latest_rung_before_its_step() -> None:
    ladder = "# rung\n3000\n9000\n"
    assert rung_for(ladder, step=8999) == 3000
    assert rung_for(ladder, step=9000) == 9000
    assert rung_for(ladder, step=100) == 0
    assert rung_for(None, step=9000) == 0


def test_a_seed_needs_its_memories_room_and_frame_counter(
    tmp_path: Path,
) -> None:
    result = check(tmp_path, record())
    assert outcome(result) == (True, False)
    missing = check(tmp_path, record(memories=False)).line
    assert "without memories" in missing
    assert "room DF8D, table DF45" in check(tmp_path, record(room=0xDF8D)).line
    late = check(tmp_path, record(counter=7838)).line
    assert "frame counter 7838, table 7839" in late


def flipped(data: bytes, offset: int) -> bytes:
    return (
        data[:offset]
        + bytes(byte ^ 1 for byte in data[offset : offset + 1])
        + data[offset + 1 :]
    )


def test_work_ram_differs_from_its_capture_only_outside_the_stack_page(
    tmp_path: Path,
) -> None:
    wram = flipped(record()[HEADER : HEADER + WRAM], 0x1F10)
    capture(tmp_path, wram)
    result = check(tmp_path, record())
    assert outcome(result) == (True, True)
    capture(tmp_path, flipped(wram, 0x0010))
    verdict = check(tmp_path, record())
    assert outcome(verdict) == (False, True)
    assert ": 1 WRAM bytes differ" in verdict.line


def test_a_table_without_a_frame_counter_takes_the_captures(
    tmp_path: Path,
) -> None:
    unknown = check(tmp_path, record(), WITHOUT_COUNTER).line
    assert "neither the table nor a capture" in unknown
    capture(tmp_path, record(counter=7838)[HEADER : HEADER + WRAM])
    late = check(tmp_path, record(), WITHOUT_COUNTER).line
    assert "frame counter 7839, table 7838" in late
    on_time = check(tmp_path, record(counter=7838), WITHOUT_COUNTER)
    assert outcome(on_time) == (True, True)


def test_seed_identity_includes_the_capture_and_index() -> None:
    first = IndexedSeed(capture="b", index=2, seed=WITH_COUNTER)
    other = IndexedSeed(capture="a", index=2, seed=WITHOUT_COUNTER)
    last = amend(other, to(IndexedSeed, capture="b", index=1))
    result = indexed_seeds(FrozenList(first, other, last))
    assert isinstance(result, Ok)
    (a, _), (b, seeds) = result.value.items()
    assert (a, b) == ("a", "b")
    assert FrozenList.of(seeds.items()) == (
        (2, WITH_COUNTER),
        (1, WITHOUT_COUNTER),
    )
    repeated = indexed_seeds(
        FrozenList(
            first,
            other,
            amend(first, to(IndexedSeed, seed=WITHOUT_COUNTER)),
        )
    )
    assert isinstance(repeated, Err)
    assert str(repeated.error) == "capture b: seed 2 given twice"


def test_longest_replay_runs_first_and_preserves_each_windows_order() -> None:
    short = amend(CUT, to(Cut, rung=8000, frame=9000))
    late = amend(CUT, to(Cut, index=2, frame=8600))
    longest, shorter = window_order(FrozenList(short, late, CUT))
    assert longest.cuts == (late, CUT)
    assert shorter.cuts == (short,)


def test_wram_capture_must_have_all_and_only_wram(tmp_path: Path) -> None:
    for data in (bytes(WRAM - 1), bytes(WRAM + 1)):
        capture(tmp_path, data)
        result = check(tmp_path, record())
        assert outcome(result) == (False, False)


@pytest.mark.parametrize(
    ("bad", "reason"),
    FrozenList(
        (patched(record(), 0, b"OHR1"), "missing OHR2 header"),
        (record()[: HEADER - 1], "missing OHR2 header"),
        (patched(record(), 4, b"\x03"), "cut tag"),
        (patched(record(), 9, b"\x01"), "pad poll tag"),
        (patched(record(), 14, b"\x01"), "wait entry tag"),
        (patched(record(), 19, b"\x01"), "scan tag"),
        (patched(record(), 41, b"\x01"), "CPU mode tag"),
        (patched(record(), 42, b"\x01"), "capture tag"),
        (record(memories=False) + PPU, "without memories"),
        (record()[:-1], "truncated OHR2 memories"),
        (record() + b"\0", "stream header"),
        (record() + b"OHS1\x04" + PPU[5:], "stream header"),
        (record() + b"OHS2\x04" + PPU[5:], "stream header"),
        (record() + PPU[:-1], "PPU length"),
        (record() + PPU + b"\0", "PPU length"),
        (record() + APU[:-1], "APU length"),
        (record() + APU + b"\0", "APU length"),
        (record() + APU[:-3] + b"\x01\0\1", "APU access"),
        (record() + APU[:-3] + b"R\4\1", "APU access"),
    ),
    ids=(
        "legacy-magic",
        "short-header",
        "cut-tag",
        "pad-tag",
        "wait-tag",
        "scan-tag",
        "cpu-tag",
        "capture-tag",
        "registers",
        "short-memories",
        "trailing-memories",
        "legacy-streams",
        "numeric-stream-tag",
        "short-ppu",
        "trailing-ppu",
        "short-apu",
        "trailing-apu",
        "legacy-apu-kind",
        "bad-apu-port",
    ),
)
def test_check_and_realign_refuse_malformed_record_before_reading_wram(
    tmp_path: Path,
    bad: bytes,
    reason: str,
) -> None:
    result = check(tmp_path, bad)
    assert outcome(result) == (False, False)
    assert reason in result.line
    with pytest.raises(ValueError, match=reason):
        _ = job(tmp_path).run("realign")


def test_cut_checks_full_records_with_supported_streams(tmp_path: Path) -> None:
    for streams in (b"", PPU, APU):
        assert outcome(check(tmp_path, record() + streams)) == (True, False)


@pytest.mark.parametrize(
    ("recut", "reason"),
    FrozenList(
        (record() + PPU, ""),
        (patched(record() + PPU, 0, b"OHR1"), "missing OHR2 header"),
        (record() + PPU[:-1], "PPU length"),
        (record() + PPU + b"\0", "PPU length"),
        (record() + APU, "expected full OHR2"),
        (record(counter=7838) + PPU, "frame counter"),
    ),
    ids=(
        "ppu",
        "legacy-magic",
        "short-ppu",
        "trailing-ppu",
        "apu",
        "wrong-counter",
    ),
)
def test_realign_checks_recovered_record_before_replacing_seed(
    tmp_path: Path,
    recut: bytes,
    reason: str,
) -> None:
    base = job(tmp_path)
    before = record(counter=7838) + PPU
    stem = base.out / "any-boundary/0001"
    state, cut = stem.with_suffix(".lss"), stem.with_suffix(".record")
    _ = cut.write_bytes(before)

    def logged(
        command: OrderedSequence[str],
        *,
        log: Path,
        check: bool = False,
    ) -> int:
        assert log.name == "realign-any-boundary-1.log"
        assert check
        assert "--ppu" in command
        *_, stage_path = command
        _ = (Path(stage_path) / state.name).write_bytes(b"new synthetic state")
        _ = (Path(stage_path) / cut.name).write_bytes(recut)
        return 0

    working = amend(base, to(Relock, execute=logged))
    if reason:
        with pytest.raises(ValueError, match=reason):
            _ = working.run("realign")
    else:
        assert working.run("realign")
    assert cut.read_bytes() == (before if reason else recut)
    assert state.read_bytes() == (
        b"state" if reason else b"new synthetic state"
    )


def test_recut_requires_current_plain_reference_and_exact_ppu(
    tmp_path: Path,
) -> None:
    before = record()
    old, work = tmp_path / "old", tmp_path / "work"
    for folder in (old, work):
        seed = folder / "seeds/any-boundary/0001"
        seed.parent.mkdir(parents=True)
        with ZipFile(seed.with_suffix(".lss"), "w") as state:
            state.writestr("corestate", b"synthetic")
    original = old / "seeds/any-boundary/0001.record"
    recut = work / "seeds/any-boundary/0001.record"
    for reference, data, reason in (
        (before, before + PPU, ""),
        (patched(before, 0, b"OHR1"), before + PPU, "reference: missing OHR2"),
        (before[:-1], before + PPU, "reference: truncated"),
        (before + PPU, before + PPU, "reference: expected"),
        (before, before + APU, "re-cut: expected"),
        (before, before + PPU[:-1], "re-cut: wrong OHS2 PPU length"),
        (before, before + PPU + b"\0", "re-cut: wrong OHS2 PPU length"),
        (before, patched(before, MEMORY_END - 1, b"X") + PPU, "differs"),
    ):
        _ = original.write_bytes(reference)
        _ = recut.write_bytes(data)
        line = relock.compared(
            old, work=work, capture="any-boundary", index="0001"
        )
        if reason:
            assert line.startswith("FAIL")
            assert reason in line
        else:
            assert line.startswith("ok")


def test_partial_recut_refuses_retired_unselected_records(
    tmp_path: Path,
) -> None:
    old, work = tmp_path / "old", tmp_path / "work"
    for index, data in (
        ("0001", record()),
        ("0002", patched(record(), 0, b"OHR1")),
    ):
        seed = old / "seeds/any-boundary" / f"{index}.record"
        seed.parent.mkdir(parents=True, exist_ok=True)
        _ = seed.write_bytes(data)

    lock = tmp_path / "lock.toml"
    _ = lock.write_text(
        'format = 2\n[[row]]\nid = "row"\nstart = "any-boundary:1"\n'
    )
    with pytest.raises(ValueError, match=r"0002\.record: missing OHR2 header"):
        _ = relock.ppu_recut(
            relock.Recut(
                old=old, plan=tmp_path / "missing-plan", work=work, lock=lock
            ),
            rows=FrozenList("row"),
            environment=FrozenOrderedDict[str, str](),
        )


@pytest.mark.parametrize("changed", FrozenList("projectid", "input"))
def test_recut_refuses_a_changed_locked_state_before_starting(
    tmp_path: Path,
    changed: str,
) -> None:
    old, work = tmp_path / "old", tmp_path / "work"
    stem = old / "seeds/any-boundary/0001"
    stem.parent.mkdir(parents=True)
    state = stem.with_suffix(".lss")
    _ = stem.with_suffix(".record").write_bytes(record())
    members = (("projectid", b"invented-project"), ("input", b"invented-pads"))
    with ZipFile(state, "w") as archive:
        for name, value in members:
            archive.writestr(name, value)
    lock = tmp_path / "lock.toml"
    pin = sha256(state.read_bytes()).hexdigest()
    _ = lock.write_text(f"""format = 2
[[row]]
id = "row"
start = "any-boundary:1"
seed_record = "{pin}"
""")
    relock.check_old_states(old, lock_path=lock)
    with ZipFile(state, "w") as archive:
        for name, value in members:
            archive.writestr(name, b"changed" if name == changed else value)
    with pytest.raises(ValueError, match=r"0001\.lss: saved state differs"):
        _ = relock.ppu_recut(
            relock.Recut(
                old=old, plan=tmp_path / "missing-plan", work=work, lock=lock
            ),
            rows=FrozenList("row"),
            environment=FrozenOrderedDict[str, str](),
        )
    assert not work.exists()


@pytest.mark.parametrize(
    ("data", "status", "reason"),
    FrozenList(
        (record() + PPU, 0, ""),
        (record() + APU, 0, "expected full OHR2"),
        (record() + PPU, 1, "window any-0 failed"),
    ),
    ids=("ppu", "apu", "failed-recorder"),
)
def test_cut_requires_a_successful_full_ppu_recording(
    tmp_path: Path,
    data: bytes,
    status: int,
    reason: str,
) -> None:
    base = job(tmp_path)

    def logged(
        command: OrderedSequence[str],
        *,
        log: Path,
        check: bool = False,
    ) -> int:
        assert log.name == "any-0.log"
        assert not check
        assert "--ppu" in command
        *_, destination = command
        _ = (Path(destination) / "0001.record").write_bytes(data)
        return status

    working = amend(base, to(Relock, execute=logged))
    if reason:
        with pytest.raises(ValueError, match=reason):
            _ = working.run("cut")
    else:
        assert working.run("cut")
