lazy from pathlib import Path

from checks.runtime import notes
from checks.runtime.process import output
lazy from std.collections import FrozenList

from sm_tools.ci.core.codebase import held_alone
from sm_tools.ci.core.game_boundary import LEDGER
from sm_tools.ci.core.trend import RECORD, Figures, history
from sm_tools.ci.shell.game_boundary import parsed
from sm_tools.repository.shell.progress import read_admitted, read_progress
from sm_tools.shell.decoding import command_text
lazy from sm_tools.ci.core.trend import Point


def measured(root: Path) -> Figures:
    held, alone = held_alone(read_progress(root), read_admitted(root))
    modules = parsed((root / LEDGER).read_text(encoding="utf-8"))
    return Figures(held, alone, sum(modules.values()))


def main_history(root: Path, revision: str) -> FrozenList[Point]:
    log = output(
        "git",
        "log",
        "--first-parent",
        f"--notes={notes.REF}",
        f"--format={RECORD}%H%n%N",
        revision,
        cwd=root,
    )
    return history(command_text(log, "git", root))
