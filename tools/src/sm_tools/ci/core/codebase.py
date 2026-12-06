import json
from itertools import starmap
from pathlib import PurePosixPath
lazy from collections.abc import Sequence

from sm_tools.repository.progress import count
lazy from sm_tools.repository.data import (
    Admitted,
    FrameSpan,
    ReceiptResult,
    RunnerReceipt,
    Stretch,
)
lazy from sm_tools.repository.files import Repository
lazy from sm_tools.repository.progress import Owned, Progress, Stop, Tagged

COUNT_FIELDS = ("lines", "code", "comments", "blanks")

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


ISSUES = "https://github.com/JimLundin/sm-decomp/issues"
COMMITS = "https://github.com/JimLundin/sm-decomp/commit"

ADMITTED_HEADING = (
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


MOVIE_CELLS = 40
STRETCH_CELLS = 20
UNHELD = "░"
FROM_POWER_ON = "█"
FROM_A_SEED = "▓"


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


def _place(stretch: Stretch, total: int) -> str:
    first, last = stretch.frames
    return "".join(
        "━" if start <= end and start <= last and first <= end else "·"
        for start, end in (
            cell_frames(cell, total) for cell in range(MOVIE_CELLS)
        )
    )


STRETCH_HEADING = (
    "### By stretch\n\nA ✓ marks a stretch completed in a single run from "
    "power-on. The first stretch still in progress from power-on is in "
    "bold.\n\n| Stretch | In the movie | From power-on | Work |\n"
    "| --- | --- | --- | --- |\n"
)


def stretch_table(progress: Progress) -> str:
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
        issue = part.stretch.issue
        row = (
            f"| {name} | `{_place(part.stretch, progress.total)}` | "
            f"`{bar(part.from_power_on, frames, STRETCH_CELLS)}`{mark} | "
            f"[#{issue}]({ISSUES}/{issue}) |\n"
        )
        rows.append(row)
    return STRETCH_HEADING + "".join(rows)


def _issue_links(issues: Sequence[int]) -> str:
    return ", ".join(f"[#{issue}]({ISSUES}/{issue})" for issue in issues)


NO_POWER_ON = "No run plays from power-on yet.\n\n"
NO_STOP = "The run from power-on holds every cut it was asked for.\n\n"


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


def frontier_markdown(progress: Progress, admitted: Sequence[Admitted]) -> str:
    borrowed = [entry for entry in admitted if entry.kind == "borrowed"]
    held = progress.from_power_on
    alone = 0 if borrowed else held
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
    return f"{intro}```text\n{drawn}  {shares}\n```\n\n{legend}{stretch_table(progress)}"


RECEIPTS_HEADING = (
    "### Runner receipts\n\nThe receipts of the last CI run on main that "
    "uploaded them: each selection the runner ran, the revision it ran at "
    "and what passed. A selection that fails names its builds and jobs that "
    "didn't pass.\n\n"
)
NO_RECEIPTS = "CI on main has uploaded no runner receipts yet.\n"
RECEIPTS_TABLE = (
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
