import sys
lazy from collections.abc import Sequence

from sm_tools.lane.core.worktree import USAGE as WORKTREE_USAGE
lazy from sm_tools.lane.shell import land, worktree

USAGE = "usage: lane {worktree,land} [ARG ...]"


def dispatch(arguments: Sequence[str]) -> int:
    match arguments:
        case ["worktree", "--help" | "-h"]:
            print(WORKTREE_USAGE)
            return 0
        case ["worktree", *args]:
            return worktree.run(args)
        case ["land", *args]:
            return land.run(args)
        case ["--help"] | ["-h"]:
            print(USAGE)
            return 0
        case _:
            print(USAGE, file=sys.stderr)
            return 2


def main() -> int:
    return dispatch(sys.argv[1:])
