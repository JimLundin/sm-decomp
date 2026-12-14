from enum import Enum
from typing import Final
lazy from collections.abc import Sequence

from std.collections import FrozenList

UNSEEN_TOOLS: Final = FrozenList(("WebFetch", "WebSearch"))


class Role(Enum):
    IMPLEMENTER = "implementer"
    REVIEWER = "reviewer"


def deny_rules(
    worktree: str, paths: Sequence[str], *, commands: Sequence[str]
) -> FrozenList[str]:
    reads = (f"Read(/{worktree}/{path})" for path in paths)
    run = (f"Bash({command} *)" for command in commands)
    return FrozenList((*reads, *UNSEEN_TOOLS, *run))
