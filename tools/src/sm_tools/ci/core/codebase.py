from json import dumps
from operator import attrgetter
from pathlib import PurePosixPath
from typing import Final, final
lazy from collections.abc import Iterable, Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok
lazy from std.collections import ReadableMapping, ReadableSequence
lazy from std.result import Result

from sm_tools.repository.core.progress import count
lazy from sm_tools.repository.core.data import (
    Admitted,
    FrameSpan,
    ReceiptResult,
    RunnerReceipt,
    Stretch,
)
lazy from sm_tools.repository.core.files import File, Repository
lazy from sm_tools.repository.core.progress import (
    Owned,
    Progress,
    RunProgress,
    Stop,
    StretchProgress,
    Tagged,
)

COUNT_FIELDS: Final = ("lines", "code", "comments", "blanks")

type Row = FrozenList[str | int | None]
type Tree = FrozenOrderedDict[str, Tree | Row]


@final
@record
class _Placed:
    parts: FrozenList[str]
    row: Row


def _leaf(entry: _Placed) -> tuple[str, Row] | None:
    match entry.parts:
        case (name,):
            return (name, entry.row)
        case _:
            return None


def _folder(entry: _Placed) -> str | None:
    match entry.parts:
        case (folder, _, *_):
            return folder
        case _:
            return None


def _branch(placed: ReadableSequence[_Placed]) -> Tree:
    leaves = (leaf for entry in placed if (leaf := _leaf(entry)))
    folders = FrozenOrderedSet(
        folder for entry in placed if (folder := _folder(entry))
    )
    return FrozenOrderedDict((
        *leaves,
        *(
            (folder, _branch(FrozenList(_inside(placed, folder=folder))))
            for folder in folders
        ),
    ))


def _within(entry: _Placed, *, folder: str) -> _Placed | None:
    match entry.parts:
        case (head, second, *rest) if head == folder:
            return _Placed(parts=FrozenList((second, *rest)), row=entry.row)
        case _:
            return None


def _inside(
    placed: ReadableSequence[_Placed], *, folder: str
) -> Iterator[_Placed]:
    return (
        inner
        for entry in placed
        if (inner := _within(entry, folder=folder)) is not None
    )


def _file_as_folder(placed: ReadableSequence[_Placed]) -> str | None:
    files = FrozenOrderedSet(PurePosixPath(*entry.parts) for entry in placed)
    return next(
        (
            str(path)
            for path in files
            if any(parent in files for parent in path.parents)
        ),
        None,
    )


def _counted(files: Iterable[File]) -> Iterator[_Placed]:
    for file in files:
        counts = file.counts
        if counts is not None and file.language is not None:
            yield _Placed(
                parts=FrozenList(file.path.parts),
                row=FrozenList((
                    file.language,
                    counts.lines,
                    counts.code,
                    counts.comments,
                    counts.blanks,
                )),
            )


def embedded_tree(repository: Repository) -> Result[str, str]:
    return _embedded(repository.revision, files=repository.files)


def _embedded(
    revision: str | None, *, files: ReadableMapping[PurePosixPath, File]
) -> Result[str, str]:
    placed = FrozenList(_counted(files.values()))
    if clash := _file_as_folder(placed):
        return Err(f"file used as a directory in the report: {clash}")
    return Ok(
        dumps(
            FrozenOrderedDict.of({
                "revision": revision,
                "fileFields": ("language", *COUNT_FIELDS),
                "tree": _branch(placed),
            }),
            separators=(",", ":"),
            sort_keys=True,
            default=dict,
        ).replace("<", "\\u003c")
    )


ISSUES: Final = "https://github.com/JimLundin/sm-decomp/issues"
COMMITS: Final = "https://github.com/JimLundin/sm-decomp/commit"

ADMITTED_HEADING: Final = (
    "### What the played runs take from the records\n\n"
    "Each input a played run borrows from the records, each fact its seed "
    "holds, and each field its comparison masks, under the issue that owns "
    "removing it. A masked field no issue owns yet is listed under its domain "
    "tag. A run plays alone once it admits none of them.\n"
)


def _listed(label: str, *, items: ReadableSequence[str]) -> str:
    if not items:
        return ""
    lines = "".join(f"  - {item}\n" for item in items)
    return f"- {label}:\n{lines}"


def admitted_markdown(
    owners: ReadableSequence[Owned], *, tags: ReadableSequence[Tagged] = ()
) -> str:
    sections = (
        f"\n#### [#{owner.issue}]({ISSUES}/{owner.issue})\n\n"
        + _listed("Borrowed", items=owner.borrowed)
        + _listed("Held by the seed", items=owner.seed_held)
        + _listed("Masked", items=owner.masked)
        for owner in owners
    )
    by_tag = (
        f"\n#### Domain {group.tag}\n\n" + _listed("Masked", items=group.masked)
        for group in tags
    )
    return ADMITTED_HEADING + "".join(sections) + "".join(by_tag)


MOVIE_CELLS: Final = 40
STRETCH_CELLS: Final = 20
UNHELD: Final = "░"
FROM_POWER_ON: Final = "█"
FROM_A_SEED: Final = "▓"


def cell_frames(cell: int, *, total: int) -> FrameSpan:
    return (cell * total // MOVIE_CELLS + 1, (cell + 1) * total // MOVIE_CELLS)


def percent(frames: int, *, total: int) -> str:
    if frames <= 0 or total <= 0:
        tenths = 0
    elif frames >= total:
        tenths = 1000
    else:
        tenths = min(max(frames * 1000 // total, 1), 999)
    return f"{tenths // 10}.{tenths % 10}%"


def bar(frames: int, *, total: int, cells: int) -> str:
    if frames <= 0 or total <= 0:
        full = 0
    else:
        full = max(1, min(frames, total) * cells // total)
    return FROM_POWER_ON * full + UNHELD * (cells - full)


@final
@record
class _CellCount:
    frames: int
    held: int
    from_power_on: int


def _cell_count(
    span: FrameSpan, *, held: ReadableSequence[FrameSpan], from_power_on: int
) -> _CellCount:
    first, last = span
    return _CellCount(
        frames=last - first + 1,
        held=count(held, first=first, last=last),
        from_power_on=max(0, min(from_power_on, last) - first + 1),
    )


def _cell(counted: _CellCount) -> str:
    if counted.held <= counted.frames - counted.held:
        return UNHELD
    if counted.from_power_on > counted.held - counted.from_power_on:
        return FROM_POWER_ON
    return FROM_A_SEED


def headline(
    held: ReadableSequence[FrameSpan], *, total: int, from_power_on: int
) -> str:
    counted = FrozenList(
        _cell_count(
            cell_frames(cell, total=total),
            held=held,
            from_power_on=from_power_on,
        )
        for cell in range(MOVIE_CELLS)
    )
    cells = "".join(map(_cell, counted))
    if count(held, first=1, last=total) >= total or UNHELD in cells:
        return cells
    unheld = FrozenList(cell.frames - cell.held for cell in counted)
    emptiest = unheld.index(max(unheld))
    return cells[:emptiest] + UNHELD + cells[emptiest + 1 :]


def _overlaps(span: FrameSpan, *, first: int, last: int) -> bool:
    start, end = span
    return start <= end and start <= last and first <= end


def _place(stretch: Stretch, *, total: int) -> str:
    first, last = stretch.frames
    return "".join(
        "━"
        if _overlaps(cell_frames(cell, total=total), first=first, last=last)
        else "·"
        for cell in range(MOVIE_CELLS)
    )


STRETCH_HEADING: Final = (
    "### By stretch\n\nEach stretch's frames held from power-on and from any "
    "seed, with overlapping runs counted once. The frames held from any seed "
    "are split into those played alone and those held only with inputs "
    "borrowed from the records. A ✓ marks a stretch completed in a single run "
    "from power-on. The first stretch still in progress from power-on is in "
    "bold.\n\n| Stretch | In the movie | From power-on | From any seed | "
    "Played alone | With borrowed inputs | Work |\n"
    "| --- | --- | --- | --- | --- | --- | --- |\n"
)


def share(frames: int, *, total: int) -> str:
    return f"{frames:,} / {total:,} ({percent(frames, total=total)})"


def _complete(part: StretchProgress) -> bool:
    first, last = part.stretch.frames
    return part.from_power_on == last - first + 1


def _stretch_row(
    part: StretchProgress, *, total: int, borrowing: bool, bold: bool
) -> str:
    first, last = part.stretch.frames
    frames = last - first + 1
    name = f"**{part.stretch.name}**" if bold else part.stretch.name
    mark = "&nbsp;✓" if _complete(part) else ""
    alone = 0 if borrowing else part.passing
    issue = part.stretch.issue
    return (
        f"| {name}<br>{first:,} to {last:,} | "
        f"`{_place(part.stretch, total=total)}` | "
        f"`{bar(part.from_power_on, total=frames, cells=STRETCH_CELLS)}`"
        f"{mark}<br>"
        f"{share(part.from_power_on, total=frames)} | "
        f"{share(part.passing, total=frames)} | "
        f"{share(alone, total=frames)} | "
        f"{share(part.passing - alone, total=frames)} | "
        f"[#{issue}]({ISSUES}/{issue}) |\n"
    )


def stretch_table(
    progress: Progress, *, admitted: ReadableSequence[Admitted]
) -> str:
    borrowing = any(entry.kind == "borrowed" for entry in admitted)
    bolded = next(
        (
            index
            for index, part in enumerate(progress.stretches)
            if not _complete(part)
        ),
        None,
    )
    return STRETCH_HEADING + "".join(
        _stretch_row(
            part,
            total=progress.total,
            borrowing=borrowing,
            bold=index == bolded,
        )
        for index, part in enumerate(progress.stretches)
    )


def _issue_links(issues: ReadableSequence[int]) -> str:
    return ", ".join(f"[#{issue}]({ISSUES}/{issue})" for issue in issues)


NO_POWER_ON: Final = "No run plays from power-on yet.\n\n"
NO_STOP: Final = "The run from power-on holds every cut it was asked for.\n\n"


def _stop_text(stop: Stop | None, *, total: int, held: int) -> str:
    if stop is None:
        return NO_STOP if held else NO_POWER_ON
    why = f"{stop.status}: {stop.reason}" if stop.reason else stop.status
    if stop.issue is not None:
        owner = f", work in {_issue_links((stop.issue,))}"
    elif stop.frame > total:
        owner = ", past the milestone's last frame"
    else:
        owner = ""
    return f"It stops at frame {stop.frame:,} ({why}){owner}.\n\n"


def held_alone(
    progress: Progress, *, admitted: ReadableSequence[Admitted]
) -> tuple[int, int]:
    borrowed = any(entry.kind == "borrowed" for entry in admitted)
    held = progress.from_power_on
    return held, 0 if borrowed else held


def frontier_markdown(
    progress: Progress,
    *,
    admitted: ReadableSequence[Admitted],
    movie_frames: int,
    category: str,
) -> str:
    borrowed = FrozenList(
        entry for entry in admitted if entry.kind == "borrowed"
    )
    held, alone = held_alone(progress, admitted=admitted)
    total = progress.total
    figures = (
        f"### {progress.name}\n\n"
        f"- **{held:,} of {total:,}** cuts held from power-on\n"
        f"- **{alone:,} of {total:,}** cuts held from power-on with nothing "
        "borrowed\n"
        f"- **{progress.consecutive_frames:,} of {movie_frames:,}** consecutive frames "
        f"from power-on in the full {category} movie "
        f"({percent(progress.consecutive_frames, total=movie_frames)})\n\n"
    )
    stop = _stop_text(progress.stop, total=total, held=held)
    if not borrowed:
        return figures + stop + "The run borrows nothing from the records.\n"
    items = "".join(
        f"- {entry.item} ({_issue_links(entry.issues)})\n" for entry in borrowed
    )
    lead = (
        f"The run borrows {len(borrowed)} inputs from the records, each "
        "with the issue that owns removing it:\n\n"
    )
    return figures + stop + lead + items


PLAYED_ALONE: Final = "█"
PLAYED_BORROWING: Final = "▒"
STOPPED: Final = "┃"
TIMELINE_HEADING: Final = (
    "### Movie timeline\n\nEach played run where it lies in the movie, on "
    "the headline's cells: from power-on or from the frame after its seed, "
    f"to the last frame it held. `{PLAYED_ALONE}` held playing alone · "
    f"`{PLAYED_BORROWING}` held only with inputs borrowed from the records · "
    f"`{STOPPED}` the frame where it stopped. Hover a run for its exact "
    "frames, its stop and what it borrows.\n\n"
    "| Run | In the movie | Frames | Stop |\n| --- | --- | --- | --- |\n"
)
NOT_PLAYED: Final = "·"
BAND: Final = "▀"
NEXT_BAND: Final = "▄"


def _band(stretches: ReadableSequence[Stretch], *, total: int) -> str:
    def glyph(cell: int) -> str:
        frame, _ = cell_frames(cell, total=total)
        at = next(
            (
                index
                for index, (first, last) in enumerate(
                    stretch.frames for stretch in stretches
                )
                if first <= frame <= last
            ),
            0,
        )
        return BAND if at % 2 == 0 else NEXT_BAND

    return "".join(map(glyph, range(MOVIE_CELLS)))


def stopped_frame(run: RunProgress) -> int | None:
    return None if run.outcome.status == "pass" else run.stop_frame


def run_span(run: RunProgress, *, total: int, borrowing: bool) -> str:
    held = PLAYED_BORROWING if borrowing else PLAYED_ALONE
    stop = stopped_frame(run)
    cells = (cell_frames(cell, total=total) for cell in range(MOVIE_CELLS))
    return "".join(
        STOPPED
        if stop is not None and first <= stop <= last
        else held
        if run.frames is not None
        and _overlaps(run.frames, first=first, last=last)
        else NOT_PLAYED
        for first, last in cells
    )


def _frames_text(run: RunProgress) -> str:
    if run.frames is None:
        return "none"
    first, last = run.frames
    return f"{first:,} to {last:,}"


def _start_text(run: RunProgress) -> str:
    if run.power_on:
        return "from power-on"
    return f"from the seed at frame {run.seed_frame:,}"


def _stop_cell(run: RunProgress) -> str:
    stop = stopped_frame(run)
    if stop is None:
        return f"holds through cut {run.end:,}"
    outcome = run.outcome
    reason = outcome.details.dependency or outcome.details.field
    why = f"{outcome.status}: {reason}" if reason else outcome.status
    return f"frame {stop:,} ({why})"


def _title(text: str) -> str:
    return (
        text
        .replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("|", "\\|")
        .replace("\n", " ")
    )


def _hover(run: RunProgress, *, borrowed: ReadableSequence[str]) -> str:
    stop = stopped_frame(run)
    stops = (
        f"stops at frame {stop:,}"
        if stop is not None
        else f"holds every cut through {run.end:,}"
    )
    lends = (
        "borrows: " + "; ".join(borrowed)
        if borrowed
        else "borrows nothing from the records"
    )
    return f"{run.row} {_start_text(run)}: frames {_frames_text(run)}, {stops}; {lends}"


def _work(run: RunProgress, *, stretches: ReadableSequence[Stretch]) -> str:
    frame = run.seed_frame + 1
    return next(
        (
            f"{ISSUES}/{stretch.issue}"
            for stretch, (first, last) in (
                (stretch, stretch.frames) for stretch in stretches
            )
            if first <= frame <= last
        ),
        ISSUES,
    )


def _last_frame(run: RunProgress) -> int:
    match run.frames:
        case (_, last):
            return last
        case None:
            return run.seed_frame


def _timeline_sorted(
    runs: ReadableSequence[RunProgress],
) -> FrozenList[RunProgress]:
    latest_first = sorted(runs, key=_last_frame, reverse=True)
    by_seed = sorted(latest_first, key=attrgetter("seed_frame"))
    return FrozenList(sorted(by_seed, key=attrgetter("power_on"), reverse=True))


def timeline_markdown(
    progress: Progress, *, admitted: ReadableSequence[Admitted]
) -> str:
    borrowed = FrozenList(
        entry.item for entry in admitted if entry.kind == "borrowed"
    )
    total = progress.total
    stretches = FrozenList(part.stretch for part in progress.stretches)
    band = f"| Stretches | `{_band(stretches, total=total)}` | 1 to {total:,} | |\n"
    rows = (
        (
            f"| [{_cell_text(run.row)}]({_work(run, stretches=stretches)} "
            f'"{_title(_hover(run, borrowed=borrowed))}") | '
            f"`{run_span(run, total=total, borrowing=bool(borrowed))}` | "
            f"{_frames_text(run)} | {_cell_text(_stop_cell(run))} |\n"
        )
        for run in _timeline_sorted(progress.runs)
    )
    return TIMELINE_HEADING + band + "".join(rows)


def progress_markdown(progress: Progress) -> str:
    total = progress.total
    drawn = headline(
        progress.held, total=total, from_power_on=progress.from_power_on
    )
    intro = (
        f"The milestone is **{progress.name}** in the {progress.movie}% "
        "movie. A frame passes when the engine, playing alone from a recorded "
        "seed on the movie's pads, matches every compared field at its "
        "cut.\n\n"
    )
    shares = (
        f"{percent(progress.from_power_on, total=total)} · "
        f"{percent(progress.passing, total=total)}"
    )
    legend = (
        f"`{FROM_POWER_ON}` held continuously from power-on · `{FROM_A_SEED}` "
        f"passes from a later seed · `{UNHELD}` doesn't pass yet\n\n"
    )
    return f"{intro}```text\n{drawn}  {shares}\n```\n\n{legend}"


RECEIPTS_HEADING: Final = (
    "### Runner receipts\n\nThe receipts of the last CI run on main that "
    "uploaded them: each selection the runner ran, the revision it ran at "
    "and what passed. A selection that fails names its builds and jobs that "
    "didn't pass.\n\n"
)
NO_RECEIPTS: Final = "CI on main has uploaded no runner receipts yet.\n"
RECEIPTS_TABLE: Final = (
    "| Selection | Revision | Builds | Jobs | Outcome |\n"
    "| --- | --- | --- | --- | --- |\n"
)


def _cell_text(text: str) -> str:
    return text.replace("\\", "\\\\").replace("|", "\\|")


def _passed(results: ReadableSequence[ReceiptResult]) -> str:
    passed = sum(result.outcome == "passed" for result in results)
    return f"{passed} of {len(results)}"


def _outcome(receipt: RunnerReceipt) -> str:
    if receipt.passed:
        return "passed"
    unpassed = ", ".join(
        f"{_cell_text(result.name)} {result.outcome}"
        for result in (*receipt.build, *receipt.job)
        if result.outcome != "passed"
    )
    return f"**failed**: {unpassed}" if unpassed else "**failed**: no jobs"


def _receipt_row(receipt: RunnerReceipt) -> str:
    revision = receipt.revision
    return (
        f"| {_cell_text(receipt.selection)} | "
        f"[`{revision[:12]}`]({COMMITS}/{revision}) | "
        f"{_passed(receipt.build)} | {_passed(receipt.job)} | "
        f"{_outcome(receipt)} |\n"
    )


def receipts_markdown(receipts: ReadableSequence[RunnerReceipt]) -> str:
    if not receipts:
        return RECEIPTS_HEADING + NO_RECEIPTS
    rows = "".join(
        map(_receipt_row, sorted(receipts, key=attrgetter("selection")))
    )
    return RECEIPTS_HEADING + RECEIPTS_TABLE + rows
