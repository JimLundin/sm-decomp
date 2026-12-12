import json
from itertools import starmap
from pathlib import PurePosixPath
from typing import Final
lazy from collections.abc import Sequence

from sm_tools.repository.core.progress import count
lazy from sm_tools.repository.core.data import (
    Admitted,
    FrameSpan,
    ReceiptResult,
    RunnerReceipt,
    Stretch,
)
lazy from sm_tools.repository.core.files import Repository
lazy from sm_tools.repository.core.progress import (
    Owned,
    Progress,
    RunProgress,
    Stop,
    Tagged,
)

COUNT_FIELDS: Final = ("lines", "code", "comments", "blanks")

type Tree = dict[str, Tree | tuple[str | None, int, int, int, int]]


def placed(
    root: Tree, path: str, entry: tuple[str | None, int, int, int, int]
) -> None:
    *folders, name = PurePosixPath(path).parts
    directory = root
    for part in folders:
        child = directory.setdefault(part, {})
        if not isinstance(child, dict):
            msg = f"file used as a directory in the report: {path}"
            raise TypeError(msg)
        directory = child
    directory |= {name: entry}


def embedded_tree(repository: Repository) -> str:
    match repository:
        case {"revision": revision, "files": files}:
            pass
        case _:
            raise KeyError(repository)
    root: Tree = {}
    for file in files.values():
        match file:
            case {"counts": None}:
                pass
            case {
                "path": path,
                "language": language,
                "counts": {
                    "lines": lines,
                    "code": code,
                    "comments": comments,
                    "blanks": blanks,
                },
            }:
                placed(root, path, (language, lines, code, comments, blanks))
            case _:
                raise KeyError(file)
    return json.dumps(
        {
            "revision": revision,
            "fileFields": ("language", *COUNT_FIELDS),
            "tree": root,
        },
        separators=(",", ":"),
        sort_keys=True,
    ).replace("<", "\\u003c")


ISSUES: Final = "https://github.com/JimLundin/sm-decomp/issues"
COMMITS: Final = "https://github.com/JimLundin/sm-decomp/commit"

ADMITTED_HEADING: Final = (
    "### What the played runs take from the records\n\n"
    "Each input a played run borrows from the records, each fact its seed "
    "holds, and each field its comparison masks, under the issue that owns "
    "removing it. A masked field no issue owns yet is listed under its domain "
    "tag. A run plays alone once it admits none of them.\n"
)


def _listed(label: str, items: Sequence[str]) -> str:
    if not items:
        return ""
    lines = "".join(f"  - {item}\n" for item in items)
    return f"- {label}:\n{lines}"


def admitted_markdown(
    owners: Sequence[Owned], tags: Sequence[Tagged] = ()
) -> str:
    sections = (
        f"\n#### [#{owner.issue}]({ISSUES}/{owner.issue})\n\n"
        + _listed("Borrowed", owner.borrowed)
        + _listed("Held by the seed", owner.seed_held)
        + _listed("Masked", owner.masked)
        for owner in owners
    )
    by_tag = (
        f"\n#### Domain {group.tag}\n\n" + _listed("Masked", group.masked)
        for group in tags
    )
    return ADMITTED_HEADING + "".join(sections) + "".join(by_tag)


MOVIE_CELLS: Final = 40
STRETCH_CELLS: Final = 20
UNHELD: Final = "░"
FROM_POWER_ON: Final = "█"
FROM_A_SEED: Final = "▓"


def cell_frames(cell: int, total: int) -> FrameSpan:
    return (cell * total // MOVIE_CELLS + 1, (cell + 1) * total // MOVIE_CELLS)


def percent(frames: int, total: int) -> str:
    if frames <= 0 or total <= 0:
        tenths = 0
    elif frames >= total:
        tenths = 1000
    else:
        tenths = min(max(frames * 1000 // total, 1), 999)
    return f"{tenths // 10}.{tenths % 10}%"


def bar(frames: int, total: int, cells: int) -> str:
    if frames <= 0 or total <= 0:
        full = 0
    else:
        full = max(1, min(frames, total) * cells // total)
    return FROM_POWER_ON * full + UNHELD * (cells - full)


def _cell(frames: int, held: int, from_power_on: int) -> str:
    if held <= frames - held:
        return UNHELD
    if from_power_on > held - from_power_on:
        return FROM_POWER_ON
    return FROM_A_SEED


def headline(held: Sequence[FrameSpan], total: int, from_power_on: int) -> str:
    counted = [
        (
            last - first + 1,
            count(held, first, last),
            max(0, min(from_power_on, last) - first + 1),
        )
        for first, last in (
            cell_frames(cell, total) for cell in range(MOVIE_CELLS)
        )
    ]
    cells = "".join(starmap(_cell, counted))
    if count(held, 1, total) >= total or UNHELD in cells:
        return cells
    unheld = [frames - frames_held for frames, frames_held, _ in counted]
    emptiest = unheld.index(max(unheld))
    return cells[:emptiest] + UNHELD + cells[emptiest + 1 :]


def _overlaps(span: FrameSpan, first: int, last: int) -> bool:
    start, end = span
    return start <= end and start <= last and first <= end


def _place(stretch: Stretch, total: int) -> str:
    first, last = stretch.frames
    return "".join(
        "━" if _overlaps(cell_frames(cell, total), first, last) else "·"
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


def share(frames: int, total: int) -> str:
    return f"{frames:,} / {total:,} ({percent(frames, total)})"


def stretch_table(progress: Progress, admitted: Sequence[Admitted]) -> str:
    borrowing = any(entry.kind == "borrowed" for entry in admitted)
    rows: list[str] = []
    bolded = False
    for part in progress.stretches:
        first, last = part.stretch.frames
        frames = last - first + 1
        complete = part.from_power_on == frames
        name = part.stretch.name
        if not complete and not bolded:
            bolded = True
            name = f"**{name}**"
        mark = "&nbsp;✓" if complete else ""
        alone = 0 if borrowing else part.passing
        issue = part.stretch.issue
        row = (
            f"| {name}<br>{first:,} to {last:,} | "
            f"`{_place(part.stretch, progress.total)}` | "
            f"`{bar(part.from_power_on, frames, STRETCH_CELLS)}`{mark}<br>"
            f"{share(part.from_power_on, frames)} | "
            f"{share(part.passing, frames)} | {share(alone, frames)} | "
            f"{share(part.passing - alone, frames)} | "
            f"[#{issue}]({ISSUES}/{issue}) |\n"
        )
        rows.append(row)
    return STRETCH_HEADING + "".join(rows)


def _issue_links(issues: Sequence[int]) -> str:
    return ", ".join(f"[#{issue}]({ISSUES}/{issue})" for issue in issues)


NO_POWER_ON: Final = "No run plays from power-on yet.\n\n"
NO_STOP: Final = "The run from power-on holds every cut it was asked for.\n\n"


def _stop_text(stop: Stop | None, total: int, held: int) -> str:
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
    progress: Progress, admitted: Sequence[Admitted]
) -> tuple[int, int]:
    borrowed = any(entry.kind == "borrowed" for entry in admitted)
    held = progress.from_power_on
    return held, 0 if borrowed else held


def frontier_markdown(progress: Progress, admitted: Sequence[Admitted]) -> str:
    borrowed = [entry for entry in admitted if entry.kind == "borrowed"]
    held, alone = held_alone(progress, admitted)
    total = progress.total
    figures = (
        f"### {progress.name}\n\n"
        f"- **{held:,} of {total:,}** cuts held from power-on\n"
        f"- **{alone:,} of {total:,}** cuts held from power-on with nothing "
        "borrowed\n\n"
    )
    stop = _stop_text(progress.stop, total, held)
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


def _band(stretches: Sequence[Stretch], total: int) -> str:
    def glyph(cell: int) -> str:
        frame, _ = cell_frames(cell, total)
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


def run_span(run: RunProgress, total: int, *, borrowing: bool) -> str:
    held = PLAYED_BORROWING if borrowing else PLAYED_ALONE
    stop = stopped_frame(run)
    cells = (cell_frames(cell, total) for cell in range(MOVIE_CELLS))
    return "".join(
        STOPPED
        if stop is not None and first <= stop <= last
        else held
        if run.frames is not None and _overlaps(run.frames, first, last)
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
    reason = outcome.dependency or outcome.field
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


def _hover(run: RunProgress, borrowed: Sequence[str]) -> str:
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


def _work(run: RunProgress, stretches: Sequence[Stretch]) -> str:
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


def _timeline_order(run: RunProgress) -> tuple[bool, int, int]:
    match run.frames:
        case (_, last):
            pass
        case None:
            last = run.seed_frame
    return (not run.power_on, run.seed_frame, -last)


def timeline_markdown(progress: Progress, admitted: Sequence[Admitted]) -> str:
    borrowed = [entry.item for entry in admitted if entry.kind == "borrowed"]
    total = progress.total
    stretches = [part.stretch for part in progress.stretches]
    band = f"| Stretches | `{_band(stretches, total)}` | 1 to {total:,} | |\n"
    rows = (
        (
            f"| [{_cell_text(run.row)}]({_work(run, stretches)} "
            f'"{_title(_hover(run, borrowed))}") | '
            f"`{run_span(run, total, borrowing=bool(borrowed))}` | "
            f"{_frames_text(run)} | {_cell_text(_stop_cell(run))} |\n"
        )
        for run in sorted(progress.runs, key=_timeline_order)
    )
    return TIMELINE_HEADING + band + "".join(rows)


def progress_markdown(progress: Progress) -> str:
    total = progress.total
    drawn = headline(progress.held, total, progress.from_power_on)
    intro = (
        f"The milestone is **{progress.name}** in the {progress.movie}% "
        "movie. A frame passes when the engine, playing alone from a recorded "
        "seed on the movie's pads, matches every compared field at its "
        "cut.\n\n"
    )
    shares = f"{percent(progress.from_power_on, total)} · {percent(progress.passing, total)}"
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


def _passed(results: Sequence[ReceiptResult]) -> str:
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


def receipts_markdown(receipts: Sequence[RunnerReceipt]) -> str:
    if not receipts:
        return RECEIPTS_HEADING + NO_RECEIPTS
    rows = "".join(
        map(_receipt_row, sorted(receipts, key=lambda row: row.selection))
    )
    return RECEIPTS_HEADING + RECEIPTS_TABLE + rows
