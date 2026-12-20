from dataclasses import replace
from typing import Final
lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Err, Ok

from sm_tools.oracle.core.relock import (
    COUNTER_WORD,
    HEADER,
    ROOM_WORD,
    WRAM,
    Cut,
    IndexedSeed,
    TableSeed,
    Verdict,
    indexed_seeds,
    plan_order,
    rung_for,
    window_order,
)
from sm_tools.oracle.shell.relock import Relock

ROOM: Final = 0xDF45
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


def patched(data: bytes, offset: int, value: bytes) -> bytes:
    return data[:offset] + value + data[offset + len(value) :]


def record(
    room: int = ROOM, counter: int = 7839, *, memories: bool = True
) -> bytes:
    header = patched(bytes(HEADER), HEADER - 1, bytes((int(memories),)))
    wram = patched(
        patched(bytes(WRAM), ROOM_WORD, room.to_bytes(2, "little")),
        COUNTER_WORD,
        counter.to_bytes(2, "little"),
    )
    return header + wram


def relock(tmp_path: Path, seed: TableSeed = WITH_COUNTER) -> Relock:
    (tmp_path / "out/any-boundary").mkdir(parents=True, exist_ok=True)
    _ = (tmp_path / "out/any-boundary/0001.lss").write_bytes(b"state")
    return Relock(
        plan=tmp_path / "plan",
        out=tmp_path / "out",
        logs=tmp_path / "logs",
        windows=FrozenOrderedSet[str](),
        environment=FrozenOrderedDict.of({
            "CAPTURES": str(tmp_path / "captures")
        }),
        tables=FrozenOrderedDict.of({
            "any-boundary": FrozenOrderedDict.of({1: seed})
        }),
    )


def check(
    tmp_path: Path, data: bytes, seed: TableSeed = WITH_COUNTER
) -> Verdict:
    checker = relock(tmp_path, seed)
    _ = (tmp_path / "out/any-boundary/0001.record").write_bytes(data)
    return checker.check_cut(CUT)


def capture(tmp_path: Path, data: bytes) -> None:
    folder = tmp_path / "captures/target/seeds/any-boundary"
    folder.mkdir(parents=True, exist_ok=True)
    _ = (folder / "0001-DF45-wram.bin").write_bytes(data)


def outcome(verdict: Verdict) -> tuple[bool, bool]:
    return verdict.passed, verdict.compared


def test_a_window_holds_its_captures_together_in_frame_order() -> None:
    lines = FrozenList((
        "skip 100-x 3 no-lsnes-movie",
        "cut any 9000 any-boundary 10 DF8D 12793",
        "cut any 900 any-boundary 2 DF8D 8950",
        "cut any 9000 any-boundary 4 DF45 9500",
        "derive scenario-a 5 any 5 --word 09C2=0001",
    ))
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
    assert outcome(check(tmp_path, record())) == (True, False)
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
    wram = flipped(record()[HEADER:], 0x1F10)
    capture(tmp_path, wram)
    assert outcome(check(tmp_path, record())) == (True, True)
    capture(tmp_path, flipped(wram, 0x0010))
    verdict = check(tmp_path, record())
    assert outcome(verdict) == (False, True)
    assert ": 1 WRAM bytes differ" in verdict.line


def test_a_table_without_a_frame_counter_takes_the_captures(
    tmp_path: Path,
) -> None:
    unknown = check(tmp_path, record(), WITHOUT_COUNTER).line
    assert "neither the table nor a capture" in unknown
    capture(tmp_path, record(counter=7838)[HEADER:])
    late = check(tmp_path, record(), WITHOUT_COUNTER).line
    assert "frame counter 7839, table 7838" in late
    on_time = check(tmp_path, record(counter=7838), WITHOUT_COUNTER)
    assert outcome(on_time) == (True, True)


def test_seed_identity_includes_the_capture_and_index() -> None:
    first = IndexedSeed(capture="b", index=2, seed=WITH_COUNTER)
    other = IndexedSeed(capture="a", index=2, seed=WITHOUT_COUNTER)
    last = replace(other, capture="b", index=1)
    result = indexed_seeds((first, other, last))
    assert isinstance(result, Ok)
    (a, _), (b, seeds) = result.value.items()
    assert (a, b) == ("a", "b")
    assert FrozenList(seeds.items()) == (
        (2, WITH_COUNTER),
        (1, WITHOUT_COUNTER),
    )
    repeated = indexed_seeds((
        first,
        other,
        replace(first, seed=WITHOUT_COUNTER),
    ))
    assert isinstance(repeated, Err)
    assert str(repeated.error) == "capture b: seed 2 given twice"


def test_longest_replay_runs_first_and_preserves_each_windows_order() -> None:
    short = replace(CUT, rung=8000, frame=9000)
    late = replace(CUT, index=2, frame=8600)
    longest, shorter = window_order((short, late, CUT))
    assert longest.cuts == (late, CUT)
    assert shorter.cuts == (short,)
