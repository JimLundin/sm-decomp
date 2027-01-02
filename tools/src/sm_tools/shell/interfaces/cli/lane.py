import sys
from typing import Final

from std.collections import FrozenList, OrderedSequence

from sm_tools.core.lane.worktree import USAGE
lazy from sm_tools.shell.interfaces.lane import land, worktree

LANE_USAGE: Final = "usage: lane {worktree,land} [ARG ...]"


def dispatch(arguments: OrderedSequence[str]) -> int:
    match FrozenList.of(arguments):
        case ["worktree", "--help" | "-h"]:
            _ = sys.stdout.write(f"{USAGE}\n")
            return 0
        case ["worktree", *args]:
            return worktree.run(FrozenList.of(args))
        case ["land", *args]:
            return land.run(FrozenList.of(args))
        case ["--help"] | ["-h"]:
            _ = sys.stdout.write(f"{LANE_USAGE}\n")
            return 0
        case _:
            _ = sys.stderr.write(f"{LANE_USAGE}\n")
            return 2


def main() -> int:
    return dispatch(FrozenList.of(sys.argv[1:]))
