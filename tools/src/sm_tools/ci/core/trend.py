import re
from typing import Final, final
lazy from re import Match

from std.collections import FrozenList
from std.record import record

FIGURES: Final = "figures"
LINE: Final = re.compile(r"^figures held=(\d+) alone=(\d+) decisions=(\d+)$")
FIGURES_REF: Final = "refs/notes/checks"


@final
@record
class Figures:
    held: int
    alone: int
    decisions: int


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
