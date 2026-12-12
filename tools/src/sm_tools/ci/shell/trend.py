lazy from pathlib import Path

from checks.runtime import notes
lazy from std.collections import FrozenList

from sm_tools.ci.core.codebase import held_alone
from sm_tools.ci.core.game_boundary import LEDGER
from sm_tools.ci.core.trend import RECORD, Figures, history
from sm_tools.ci.shell.game_boundary import parsed
from sm_tools.repository.shell.inventory import output
from sm_tools.repository.shell.progress import read_admitted, read_progress
lazy from sm_tools.ci.core.trend import Point


def measured(root: Path) -> Figures:
    held, alone = held_alone(read_progress(root), admitted=read_admitted(root))
    modules = parsed((root / LEDGER).read_text(encoding="utf-8"))
    return Figures(held=held, alone=alone, decisions=sum(modules.values()))


def main_history(root: Path, *, revision: str) -> FrozenList[Point]:
    log = (
        "git",
        "log",
        "--first-parent",
        f"--notes={notes.REF}",
        f"--format={RECORD}%H%n%N",
        revision,
    )
    return history(output(log, root=root))
