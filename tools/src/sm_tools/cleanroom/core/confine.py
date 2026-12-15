from enum import Enum
from typing import Final

from std.collections import FrozenList, ReadableSequence

UNSEEN_TOOLS: Final = FrozenList(("WebFetch", "WebSearch"))


class Role(Enum):
    IMPLEMENTER = "implementer"
    REVIEWER = "reviewer"


def deny_rules(
    worktree: str,
    paths: ReadableSequence[str],
    *,
    commands: ReadableSequence[str],
) -> FrozenList[str]:
    reads = (f"Read(/{worktree}/{path})" for path in paths)
    run = (f"Bash({command} *)" for command in commands)
    return FrozenList((*reads, *UNSEEN_TOOLS, *run))
