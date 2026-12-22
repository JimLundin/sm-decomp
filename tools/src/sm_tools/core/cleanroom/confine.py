from enum import Enum
from typing import Final

from std.collections import FrozenList, OrderedSequence

UNSEEN_TOOLS: Final = FrozenList(("WebFetch", "WebSearch"))


class Role(Enum):
    IMPLEMENTER = "implementer"
    REVIEWER = "reviewer"


def deny_rules(
    worktree: str,
    patterns: OrderedSequence[str],
    *,
    commands: OrderedSequence[str],
) -> FrozenList[str]:
    reads = (f"Read(/{worktree}/{path})" for path in patterns)
    run = (f"Bash({command} *)" for command in commands)
    return FrozenList((*reads, *UNSEEN_TOOLS, *run))
