import sys
from typing import Final

from std.collections import FrozenList, ReadableSequence

from sm_tools.lane.core.worktree import USAGE
lazy from sm_tools.lane.shell import land, worktree

LANE_USAGE: Final = "usage: lane {worktree,land} [ARG ...]"


def dispatch(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["worktree", "--help" | "-h"]:
            _ = sys.stdout.write(f"{USAGE}\n")
            return 0
        case ["worktree", *args]:
            return worktree.run(args)
        case ["land", *args]:
            return land.run(args)
        case ["--help"] | ["-h"]:
            _ = sys.stdout.write(f"{LANE_USAGE}\n")
            return 0
        case _:
            _ = sys.stderr.write(f"{LANE_USAGE}\n")
            return 2


def main() -> int:
    return dispatch(sys.argv[1:])
