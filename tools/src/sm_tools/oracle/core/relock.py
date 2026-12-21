import re
from operator import ne
from pathlib import PurePath
from typing import Final, NamedTuple, final
lazy from collections.abc import Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    grouped,
)
from std.record import record
from std.result import Err, Ok, Result, collected
lazy from std.collections import (
    OrderedMapping,
    OrderedSequence,
    OrderedSet,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.core.collections import first_duplicate
from sm_tools.oracle.core.raw_record import (
    HEADER,
    MEMORY_END,
    WRAM,
    Streams,
    full_refusal,
)
from sm_tools.oracle.core.scenario_seeds import SCENARIOS, planned_words

USAGE: Final = """usage: oracle relock plan NATIVE LADDERS
       oracle relock cut PLAN OUT LOGS [cut|realign|derive|check|all] [MOVIE-RUNG...]
       oracle relock ppu-recut OLD PLAN WORK [ROW...]

The lsnes re-lock's seeds.

plan: every seed the lock's rows start from that NATIVE/<capture>/NNNN.lss doesn't hold yet, one
line a seed, from the room-seed tables, the scenario edit recipes and the ladders
LADDERS/<movie>/ladder.txt, each window's captures adjacent and in frame order:
  cut MOVIE RUNG CAPTURE INDEX ROOM FRAME     a movie capture, cut from ladder rung RUNG
  derive CAPTURE INDEX BASE BASE_INDEX WORD...  a scenario seed derived from its base capture
  skip CAPTURE INDEX REASON                    a seed no lsnes movie gives

cut: runs a plan, one `oracle movie` run a window (MOVIE-RUNG), longest first, JOBS (8) at a time
and STAGGER (4) seconds apart, writing OUT/<capture>/NNNN.lss with its .record or .words and one
log a job under LOGS. realign re-cuts one step later each capture that followed step FRAME rather
than FRAME-1, which the game's frame counter shows. check holds every planned seed: a cut seed's
room and frame counter equal its table seed's (the counter read from the lsnes room capture where
the table has none), and its work RAM equals the capture's outside the stack page; a derived seed has its .words and a derivation that kept every word.
Environment: ORACLE, ROM, INPUTS (MOVIE.inputs per movie), LADDERS, CAPTURES (space-separated
folders of <dir>/target/seeds/<capture>/NNNN-ROOM-wram.bin), JOBS, STAGGER.

ppu-recut: re-cuts with the PPU tier the seed records of OLD, a decrypted relock-v2-lsnes/, that
PLAN cuts (only those ROWs start from, given ROWs). OLD must retain saved states from the
authenticated source bundle. Available saved-state pins are checked before recutting.
The reference must be a full OHR2 record without streams. The re-cut must match it with only the
OHS2 PPU stream added, and its state must match outside rerecord history. Power-on cuts start the
locked recording project with empty input. Resume cuts use the original LADDERS. The command packs and encrypts WORK/relock-v2-lsnes with
reference states and prints the lock's new `bundles` line."""
MOVIES: Final = FrozenOrderedDict.of({
    "100-": "100",
    "any-": "any",
    "low-": "low",
    "spore-": "spore",
})
STACK: Final = range(0x1F00, 0x2000)
ROOM_WORD: Final = 0x079B
COUNTER_WORD: Final = 0x05B6
BUNDLE: Final = "relock-v2-lsnes"
PHASES: Final = FrozenList(("cut", "realign", "derive", "check"))
ALL_PHASES: Final = "all"
RERECORD_HISTORY: Final = FrozenOrderedSet(("rrdata", "rerecords"))
PHASE_STEPS: Final = FrozenOrderedDict.of({
    ALL_PHASES: PHASES,
    **{phase: FrozenList((phase,)) for phase in PHASES},
})

type Seed = tuple[str, int]
type Member = tuple[str, bytes]


@final
@record
class TableSeed:
    room: str
    movie_frame: int
    nmi: int | None


@final
@record
class IndexedSeed:
    capture: str
    index: int
    seed: TableSeed


@final
@record
class Cut:
    movie: str
    rung: int
    capture: str
    index: int
    room: str
    frame: int

    @property
    def window(self) -> str:
        return f"{self.movie}-{self.rung}"


@final
@record
class Derivation:
    capture: str
    index: int
    base: str
    base_index: int
    words: FrozenList[str]


@final
@record
class Window:
    movie: str
    rung: int
    cuts: FrozenList[Cut]


@final
@record
class Player:
    oracle: str
    rom: str
    inputs: str


@final
@record
class Captured:
    path: PurePath
    wram: bytes


@final
@record
class Verdict:
    passed: bool
    compared: bool
    line: str


@final
class PlanOrder(NamedTuple):
    kind: str
    movie: str
    rung: int
    frame: int
    capture: str
    seed: int
    line: str


def seed_name(index: int) -> str:
    return f"{index:04d}"


def indexed_seeds(
    seeds: ReadableSequence[IndexedSeed],
) -> Result[OrderedMapping[str, FrozenOrderedDict[int, TableSeed]], ValueError]:
    keys = FrozenList((seed.capture, seed.index) for seed in seeds)
    match first_duplicate(keys):
        case (name, index):
            return Err(ValueError(f"capture {name}: seed {index} given twice"))
        case _:
            return Ok(seeds_by_capture(seeds))


def capture_name(seed: IndexedSeed) -> str:
    return seed.capture


def seeds_by_capture(
    seeds: ReadableSequence[IndexedSeed],
) -> OrderedMapping[str, FrozenOrderedDict[int, TableSeed]]:
    by_capture = grouped(seeds, by=capture_name)
    return FrozenOrderedDict(
        (name, FrozenOrderedDict((seed.index, seed.seed) for seed in rows))
        for name, rows in sorted(by_capture.items())
    )


def seed_toml(capture: str, *, index: int, room: str, frame: int) -> str:
    return (
        f'[[seed]]\nroom = "{room}"\nmovie_frame = {frame}\n'
        f'capture."{capture}" = {{ room_index = {index} }}\n\n'
    )


def rung_for(ladder: str | None, *, step: int) -> int:
    if ladder is None:
        return 0
    rungs = FrozenList(
        int(rung)
        for rung, *_ in (
            line.split()
            for line in ladder.splitlines()
            if line.strip() and not line.startswith("#")
        )
    )
    return max((rung for rung in rungs if rung <= step), default=0)


def derivation_of(
    words: ReadableMapping[int, int], *, capture: str, base: str, index: int
) -> Derivation:
    return Derivation(
        capture=capture,
        index=index,
        base=base,
        base_index=index,
        words=FrozenList(
            word
            for offset, value in sorted(words.items())
            for word in ("--word", f"{offset:04X}={value:04X}")
        ),
    )


def scenario_derivation(capture: str) -> Result[Derivation | None, ValueError]:
    if not capture.startswith("scenario-"):
        return Ok(None)
    match SCENARIOS.get(capture.removeprefix("scenario-")):
        case None:
            return Ok(None)
        case scenario:
            base, index = scenario.base.split(":")
            match refused := planned_words(scenario):
                case Ok(words):
                    return Ok(
                        derivation_of(
                            words, capture=capture, base=base, index=int(index)
                        )
                    )
                case _:
                    return Err(refused.error)


def numeric(text_field: str) -> int:
    match = re.match(r"\s*(-?\d+)", text_field)
    return int(match.group(1)) if match else 0


def plan_order(line: str) -> PlanOrder:
    match (*line.split(), *("",) * 7):
        case (kind, movie, rung, capture, index, _, frame, *_):
            return PlanOrder(
                kind=kind,
                movie=movie,
                rung=numeric(rung),
                frame=numeric(frame),
                capture=capture,
                seed=numeric(index),
                line=line,
            )
        case _:
            return PlanOrder(
                kind="",
                movie="",
                rung=0,
                frame=0,
                capture="",
                seed=0,
                line=line,
            )


def derive_line(
    derivation: Derivation | None, *, capture: str, index: int
) -> str:
    if derivation is None:
        return f"skip {capture} {index} no-scenario-definition"
    return " ".join((
        "derive",
        capture,
        str(index),
        derivation.base,
        str(derivation.base_index),
        *derivation.words,
    ))


def plan_line(
    start: Seed,
    *,
    held: OrderedSet[Seed],
    seeds: ReadableMapping[str, ReadableMapping[int, TableSeed]],
    ladders: ReadableMapping[str, str],
) -> Result[str | None, ValueError]:
    capture, index = start
    if (capture, index) in held:
        return Ok(None)
    if capture.startswith("scenario-"):
        match refused := scenario_derivation(capture):
            case Ok(derivation):
                return Ok(derive_line(derivation, capture=capture, index=index))
            case _:
                return Err(refused.error)
    return Ok(cut_line(start, seeds=seeds, ladders=ladders))


def cut_line(
    start: Seed,
    *,
    seeds: ReadableMapping[str, ReadableMapping[int, TableSeed]],
    ladders: ReadableMapping[str, str],
) -> str:
    capture, index = start
    movie = next(
        (
            movie
            for prefix, movie in MOVIES.items()
            if capture.startswith(prefix)
        ),
        None,
    )
    if movie is None:
        return f"skip {capture} {index} no-lsnes-movie"
    match table_seed(seeds, capture=capture, index=index):
        case None:
            return f"skip {capture} {index} no-table-seed"
        case seed:
            frame = seed.movie_frame
            rung = rung_for(ladders.get(movie), step=frame - 1)
            return f"cut {movie} {rung} {capture} {index} {seed.room} {frame}"


def table_seed(
    seeds: ReadableMapping[str, ReadableMapping[int, TableSeed]],
    *,
    capture: str,
    index: int,
) -> TableSeed | None:
    match seeds.get(capture):
        case None:
            return None
        case rows:
            return rows.get(index)


def scenario_base(
    start: Seed, *, held: OrderedSet[Seed]
) -> Result[Seed | None, ValueError]:
    capture, _ = start
    match refused := scenario_derivation(capture):
        case Ok(Derivation() as derivation) if start not in held:
            return Ok((derivation.base, derivation.base_index))
        case Ok():
            return Ok(None)
        case _:
            return Err(refused.error)


def plan(
    starts: ReadableMapping[str, Seed],
    *,
    held: OrderedSet[Seed],
    seeds: ReadableMapping[str, ReadableMapping[int, TableSeed]],
    ladders: ReadableMapping[str, str],
) -> Result[FrozenList[str], ValueError]:
    seeds_to_plan = FrozenOrderedSet(starts.values())
    match refused := collected(
        scenario_base(start, held=held) for start in seeds_to_plan
    ):
        case Ok(found):
            bases = FrozenOrderedSet(base for base in found if base is not None)
            return (
                collected(
                    plan_line(start, held=held, seeds=seeds, ladders=ladders)
                    for start in seeds_to_plan | bases
                )
                >> sorted_lines
            )
        case _:
            return Err(refused.error)


def sorted_lines(lines: ReadableSequence[str | None]) -> FrozenList[str]:
    return FrozenList(
        sorted((line for line in lines if line is not None), key=plan_order)
    )


def plan_fields(plan_text: str, *, kind: str) -> Iterator[FrozenList[str]]:
    return (
        FrozenList(fields)
        for fields in (line.split() for line in plan_text.splitlines())
        if fields[:1] == [kind]
    )


def cuts(plan_text: str, *, windows: OrderedSet[str]) -> Iterator[Cut]:
    found = (
        Cut(
            movie=movie,
            rung=int(rung),
            capture=capture,
            index=int(index),
            room=room,
            frame=int(frame),
        )
        for _, movie, rung, capture, index, room, frame, *_ in plan_fields(
            plan_text, kind="cut"
        )
    )
    return (cut for cut in found if not windows or cut.window in windows)


def is_derived_from(
    derivation: Derivation,
    *,
    windows: OrderedSet[str],
    cut: OrderedSet[Seed],
    out_held: OrderedSet[Seed],
) -> bool:
    return (
        not windows
        or (derivation.base, derivation.base_index) in cut
        or (derivation.base, derivation.base_index) in out_held
    )


def derivations(
    plan_text: str, *, windows: OrderedSet[str], out_held: OrderedSet[Seed]
) -> Iterator[Derivation]:
    cut = FrozenOrderedSet(
        (c.capture, c.index) for c in cuts(plan_text, windows=windows)
    )
    found = (
        Derivation(
            capture=capture,
            index=int(index),
            base=base,
            base_index=int(base_index),
            words=FrozenList(words),
        )
        for _, capture, index, base, base_index, *words in plan_fields(
            plan_text, kind="derive"
        )
    )
    return (
        d
        for d in found
        if is_derived_from(d, windows=windows, cut=cut, out_held=out_held)
    )


def window_of(cut: Cut) -> tuple[str, int]:
    return cut.movie, cut.rung


def window_order(found: ReadableSequence[Cut]) -> FrozenList[Window]:
    windows = FrozenList(
        Window(movie=movie, rung=rung, cuts=window_cuts)
        for (movie, rung), window_cuts in grouped(found, by=window_of).items()
    )
    return FrozenList(sorted(windows, key=window_reach, reverse=True))


def window_reach(window: Window) -> tuple[int, tuple[str, int]]:
    return max(cut.frame - cut.rung for cut in window.cuts), (
        window.movie,
        window.rung,
    )


def window_listing(windows: ReadableSequence[Window]) -> str:
    return "".join(f"{window.movie} {window.rung}\n" for window in windows)


def window_tables(window: Window) -> OrderedMapping[str, str]:
    return FrozenOrderedDict(
        (
            capture,
            "".join(
                seed_toml(c.capture, index=c.index, room=c.room, frame=c.frame)
                for c in window.cuts
                if c.capture == capture
            ),
        )
        for capture in sorted(
            FrozenOrderedSet(cut.capture for cut in window.cuts)
        )
    )


def movie_command(
    player: Player, *, frames: int, arguments: ReadableSequence[str]
) -> FrozenList[str]:
    return FrozenList((
        player.oracle,
        "movie",
        player.rom,
        player.inputs,
        "--no-memories",
        "--ppu",
        "--frames",
        str(frames),
        *arguments,
    ))


def window_frames(window: Window) -> int:
    return max(cut.frame for cut in window.cuts) + 1


def window_log(window: Window, *, status: int, seconds: int) -> str:
    return f"relock {window.movie}-{window.rung} exit {status} in {seconds}s\n"


def window_done(window: Window, *, status: int, seconds: int) -> str:
    return f"window {window.movie}-{window.rung} exit {status} in {seconds}s"


def derive_command(
    oracle: str, *, rom: str, base: str, seed: str, words: ReadableSequence[str]
) -> FrozenList[str]:
    return FrozenList((oracle, "derive-seed", rom, base, seed, *words))


def derived(derivation: Derivation, *, status: int) -> str:
    return f"relock derive {derivation.capture} exit {status}"


def derive_done(derivation: Derivation, *, status: int) -> str:
    return f"derive {derivation.capture} exit {status}"


def word(record: bytes, *, offset: int) -> int:
    return int.from_bytes(
        record[HEADER + offset : HEADER + offset + 2], "little"
    )


def expected_counter(
    seed: TableSeed | None, *, captured: bytes | None
) -> int | None:
    if seed is not None and seed.nmi is not None:
        return seed.nmi
    return (
        int.from_bytes(captured[COUNTER_WORD : COUNTER_WORD + 2], "little")
        if captured is not None and len(captured) == WRAM
        else None
    )


def realign_counter(
    record: bytes, *, expected: int | None
) -> Result[int | None, ValueError]:
    if refusal := full_refusal(record):
        return Err(ValueError(refusal))
    counter = word(record, offset=COUNTER_WORD)
    if expected is None or (counter + 1) % 0x10000 != expected:
        return Ok(None)
    return Ok(counter)


def realign_command(
    player: Player, *, state: str, cut: Cut, table_path: str, realigned: str
) -> FrozenList[str]:
    return FrozenList((
        player.oracle,
        "movie",
        player.rom,
        player.inputs,
        "--no-memories",
        "--ppu",
        "--from",
        state,
        str(cut.frame),
        "--frames",
        str(cut.frame + 2),
        "--native-seeds",
        table_path,
        realigned,
    ))


def realign_done(cut: Cut, *, counter: int, expected: int) -> str:
    return (
        f"realign {cut.capture}:{cut.index} one step later"
        f" (frame counter {counter}, capture {expected})"
    )


def seed_refusal(
    cut: Cut,
    *,
    name: str,
    record: bytes,
    expected: int | None,
    streams: Streams | None,
) -> str | None:
    if refusal := full_refusal(record, streams=streams):
        return f"FAIL {name} {refusal} ({len(record)} bytes)"
    room = f"{word(record, offset=ROOM_WORD):04X}"
    counter = word(record, offset=COUNTER_WORD)
    if room != cut.room:
        return f"FAIL {name} room {room}, table {cut.room}"
    if expected is None:
        return (
            f"FAIL {name} frame counter {counter}, and neither the table"
            " nor a capture has one"
        )
    if counter != expected:
        return f"FAIL {name} frame counter {counter}, table {expected}"
    return None


def differing_bytes(wram: bytes, *, captured: bytes) -> int:
    differences: Iterator[bool] = map(ne, wram, captured, strict=False)
    return sum(
        differs
        for offset, differs in enumerate(differences)
        if offset not in STACK
    )


def check_cut(
    cut: Cut,
    *,
    record: bytes | None,
    expected: int | None,
    captured: Captured | None,
    streams: Streams | None = None,
) -> Verdict:
    name = f"{cut.capture}:{cut.index}"
    if record is None:
        return Verdict(
            passed=False,
            compared=False,
            line=f"FAIL {name} missing ({cut.window})",
        )
    if captured is not None and len(captured.wram) != WRAM:
        return Verdict(
            passed=False,
            compared=False,
            line=f"FAIL {name} capture {captured.path} has {len(captured.wram)} WRAM bytes, expected {WRAM}",
        )
    if refusal := seed_refusal(
        cut, name=name, record=record, expected=expected, streams=streams
    ):
        return Verdict(passed=False, compared=False, line=refusal)
    at = f"{name} room {cut.room} frame {cut.frame}"
    if captured is None:
        return Verdict(
            passed=True,
            compared=False,
            line=f"ok   {at}; no lsnes capture to compare",
        )
    if differing := differing_bytes(
        record[HEADER : HEADER + WRAM], captured=captured.wram
    ):
        return Verdict(
            passed=False,
            compared=True,
            line=f"FAIL {at}: {differing} WRAM bytes differ from {captured.path}",
        )
    return Verdict(
        passed=True, compared=True, line=f"ok   {at}: 0 WRAM bytes differ"
    )


def check_derivation(
    derivation: Derivation, *, seeded: bool, log: str | None
) -> Verdict:
    name = f"{derivation.capture}:{derivation.index}"
    kept = log is not None and derived(derivation, status=0) in log.splitlines()
    if seeded and kept:
        return Verdict(
            passed=True,
            compared=False,
            line=f"ok   {name} derived, every word kept at load",
        )
    return Verdict(
        passed=False, compared=False, line=f"FAIL {name} not derived"
    )


def check_summary(seeds: int, *, compared: int, failures: int) -> str:
    return (
        f"relock check: {seeds} seeds, {compared} compared with an lsnes"
        f" capture, {failures} failing"
    )


def lock_start(
    starts: ReadableMapping[str, Seed], *, row: str, lock_path: str
) -> Result[Seed, ValueError]:
    match starts.get(row):
        case None:
            return Err(ValueError(f"{row}: no seed start in {lock_path}"))
        case start:
            return Ok(start)


def recut_targets(
    records: ReadableSequence[tuple[str, str]], *, wanted: OrderedSet[Seed]
) -> OrderedSequence[tuple[str, str]]:
    names = FrozenOrderedSet(
        (capture, seed_name(index)) for capture, index in wanted
    )
    return FrozenList(
        record for record in sorted(records) if not names or record in names
    )


def recut_line(line: str) -> tuple[tuple[str, str], str] | None:
    match line.split():
        case ["cut", _, _, capture, index, *_]:
            return (capture, seed_name(int(index))), line
        case _:
            return None


def recut_lines(plan_text: str) -> OrderedMapping[tuple[str, str], str]:
    found = FrozenList(
        cut
        for line in plan_text.splitlines()
        if (cut := recut_line(line)) is not None
    )
    first = FrozenOrderedDict(
        (key, position)
        for position, (key, _) in reversed(FrozenList(enumerate(found)))
    )
    return FrozenOrderedDict(
        (key, line)
        for position, (key, line) in enumerate(found)
        if first.get(key) == position
    )


def recut_plan(
    targets: ReadableSequence[tuple[str, str]],
    *,
    lines: ReadableMapping[tuple[str, str], str],
    plan_path: str,
) -> Result[str, ValueError]:
    if missing := FrozenList(
        f"{capture} {index}"
        for capture, index in targets
        if (capture, index) not in lines
    ):
        return Err(
            ValueError(
                f"no cut line in {plan_path} for:\n" + "\n".join(missing)
            )
        )
    return Ok(
        "".join(
            f"{line}\n"
            for target in targets
            if (line := lines.get(target)) is not None
        )
    )


def recut_count(targets: ReadableSequence[tuple[str, str]]) -> str:
    return f"{len(targets)} seed records to re-cut"


def record_refusal(name: str, *, before: bytes, after: bytes) -> str | None:
    if refusal := full_refusal(before, streams=Streams.NONE):
        return f"FAIL {name} reference: {refusal}"
    if refusal := full_refusal(after, streams=Streams.PPU):
        return f"FAIL {name} re-cut: {refusal}"
    if after[:MEMORY_END] != before:
        return (
            f"FAIL {name} re-cut differs from the reference before the PPU part"
        )
    return None


def state_verdict(name: str, *, same: bool) -> str:
    if same:
        return (
            f"ok   {name} old record + PPU part; state equal outside rerecord"
            " history"
        )
    return f"FAIL {name} state differs from the old outside rerecord history"


def recut_summary(targets: int, *, failures: int) -> str:
    return f"ppu re-cut check: {targets} records, {failures} failing"


def same_state(
    old: ReadableSequence[Member], *, new: ReadableSequence[Member]
) -> bool:
    old_names = FrozenList(name for name, _ in old)
    new_names = FrozenList(name for name, _ in new)
    old_set = FrozenOrderedSet(old_names)
    new_set = FrozenOrderedSet(new_names)
    if len(old_names) != len(old_set) or len(new_names) != len(new_set):
        return False
    if old_set != new_set:
        return False
    before = FrozenOrderedDict(old)
    after = FrozenOrderedDict(new)
    return all(
        before.get(name) == after.get(name)
        for name in old_names
        if name not in RERECORD_HISTORY
    )


def bundle_name(digest: str) -> str:
    return f"{BUNDLE}-{digest[:16]}.tar.gz.enc"


def pinned(name: str, *, digest: str, path: str) -> str:
    return (
        f"name   {name}\nsha256 {digest}\npath   {path}\n"
        f'pin    bundles = [{{ name = "{name}", sha256 = "{digest}" }}]'
    )


def not_decrypted(name: str) -> str:
    return f"{name}: does not decrypt to the tar"


def phase_steps(phase: str) -> Result[FrozenList[str], ValueError]:
    match PHASE_STEPS.get(phase):
        case None:
            return Err(ValueError(f"unknown phase {phase}"))
        case steps:
            return Ok(steps)
