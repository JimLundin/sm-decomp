lazy from pathlib import Path

import msgspec
lazy from ordered.types import FrozenList

from sm_tools.ci.core.codebase import held_alone
from sm_tools.ci.core.trend import RECORD, Figures, history
from sm_tools.repository.core.notes import NOTES
from sm_tools.repository.shell.inventory import output
from sm_tools.repository.shell.progress import read_admitted, read_progress
from sm_tools.shell.repository_data import read
lazy from sm_tools.ci.core.trend import Point

GAME_BOUNDARY = "crates/tools/src/bin/checks/game_boundary.toml"


class BoundaryModule(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    decisions: int


def measured(root: Path) -> Figures:
    held, alone = held_alone(read_progress(root), read_admitted(root))
    modules = read(root / GAME_BOUNDARY, dict[str, BoundaryModule])
    decisions = sum(module.decisions for module in modules.values())
    return Figures(held, alone, decisions)


def main_history(root: Path, revision: str) -> FrozenList[Point]:
    log = (
        "git",
        "log",
        "--first-parent",
        f"--notes={NOTES}",
        f"--format={RECORD}%H%n%N",
        revision,
    )
    return history(output(log, root))
