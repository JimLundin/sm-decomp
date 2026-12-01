import sys
lazy from collections.abc import Sequence

lazy from sm_tools.ci.shell import content

USAGE = """usage: run content"""


def dispatch(arguments: Sequence[str]) -> int:
    match arguments:
        case ["content", *args]:
            command = content.run
        case ["--help"] | ["-h"]:
            print(USAGE)
            return 0
        case _:
            print(USAGE, file=sys.stderr)
            return 2
    return command(args)


def main() -> int:
    return dispatch(sys.argv[1:])
