lazy from pathlib import Path

from sm_tools.ci.core.codebase import held_alone
from sm_tools.ci.core.game_boundary import LEDGER
from sm_tools.ci.core.trend import Figures
from sm_tools.ci.shell.game_boundary import parsed
from sm_tools.repository.shell.progress import read_admitted, read_progress


def measured(root: Path) -> Figures:
    held, alone = held_alone(read_progress(root), admitted=read_admitted(root))
    modules = parsed((root / LEDGER).read_text(encoding="utf-8"))
    return Figures(held=held, alone=alone, decisions=sum(modules.values()))
