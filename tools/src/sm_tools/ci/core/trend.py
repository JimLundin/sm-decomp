import re
from itertools import dropwhile, starmap
from typing import Final, final
lazy from re import Match

from std.collections import FrozenList
from std.record import record
lazy from std.collections import ReadableSequence

FIGURES: Final = "figures"
LINE: Final = re.compile(r"^figures held=(\d+) alone=(\d+) decisions=(\d+)$")
FIGURES_REF: Final = "refs/notes/checks"
RECORD: Final = "\x1e"
TREND_COMMITS: Final = 100
LEVELS: Final = "▁▂▃▄▅▆▇█"
GAP: Final = "·"
NO_FIGURES: Final = (
    "### Trend over main\n\nNo commit on main records its figures yet. CI "
    "records them in the note of each commit pushed to main.\n"
)


@final
@record
class Figures:
    held: int
    alone: int
    decisions: int


@final
@record
class Point:
    commit: str
    figures: Figures | None


def figures_line(figures: Figures) -> str:
    return (
        f"{FIGURES} held={figures.held} alone={figures.alone}"
        f" decisions={figures.decisions}"
    )


def _figures(match: Match[str]) -> Figures:
    held, alone, decisions = (int(value) for value in match.groups())
    return Figures(held=held, alone=alone, decisions=decisions)


def noted(note: str) -> Figures | None:
    found = (LINE.match(line.strip()) for line in note.splitlines())
    recorded = FrozenList(_figures(match) for match in found if match)
    return next(reversed(recorded), None)


def _point(record: str) -> Point:
    commit, _, note = record.partition("\n")
    return Point(commit=commit.strip(), figures=noted(note))


def history(newest_first_log: str) -> FrozenList[Point]:
    _, *records = newest_first_log.split(RECORD)
    return FrozenList(reversed(FrozenList(map(_point, records))))


def _unmeasured(point: Point) -> bool:
    return point.figures is None


def since_first_measured(points: ReadableSequence[Point]) -> FrozenList[Point]:
    return FrozenList(dropwhile(_unmeasured, points))


def _level(value: int, low: int, *, high: int) -> str:
    top = len(LEVELS) - 1
    step = top // 2 if high == low else (value - low) * top // (high - low)
    return LEVELS[step : step + 1]


def sparkline(values: ReadableSequence[int | None]) -> str:
    known = FrozenList(value for value in values if value is not None)
    if not known:
        return GAP * len(values)
    low, high = min(known), max(known)
    return "".join(
        _level(value, low, high=high) if value is not None else GAP
        for value in values
    )


def _held(figures: Figures | None) -> int | None:
    return figures.held if figures is not None else None


def _alone(figures: Figures | None) -> int | None:
    return figures.alone if figures is not None else None


def _decisions(figures: Figures | None) -> int | None:
    return figures.decisions if figures is not None else None


def _row(name: str, values: ReadableSequence[int | None]) -> str:
    known = FrozenList(value for value in values if value is not None)
    if not known:
        return f"| {name} | `{sparkline(values)}` | — | — | — |\n"
    first = next(iter(known))
    latest = next(reversed(known))
    return (
        f"| {name} | `{sparkline(values)}` | {first:,} | {latest:,} |"
        f" {min(known):,} to {max(known):,} |\n"
    )


def trend_markdown(points: ReadableSequence[Point]) -> str:
    shown = since_first_measured(points)[-TREND_COMMITS:]
    if not shown:
        return NO_FIGURES
    figures = FrozenList(point.figures for point in shown)
    gaps = sum(entry is None for entry in figures)
    first, last = next(iter(shown)).commit, next(reversed(shown)).commit
    lead = (
        f"### Trend over main\n\nThe {len(shown):,} commits on main's "
        f"first-parent line from `{first[:9]}` to `{last[:9]}`, oldest on the "
        f"left, each from the figures CI recorded for it. `{GAP}` a commit "
        f"without figures ({gaps:,} of {len(shown):,} unmeasured).\n\n"
        "| Figure | Trend | First | Latest | Range |\n"
        "| --- | --- | --- | --- | --- |\n"
    )
    rows = (
        ("Cuts held from power-on", FrozenList(map(_held, figures))),
        ("Cuts held with nothing borrowed", FrozenList(map(_alone, figures))),
        ("Decisions game holds", FrozenList(map(_decisions, figures))),
    )
    return lead + "".join(starmap(_row, rows))
