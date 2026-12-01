import sys
lazy from collections.abc import Sequence

lazy from sm_tools.ci.shell import content
lazy from sm_tools.cleanroom.shell import adjusted_vectors_run

USAGE = """usage: run vectors [DOMAIN ...] | content"""


def dispatch(arguments: Sequence[str]) -> int:
    match arguments:
        case ["vectors", *args]:
            command = adjusted_vectors_run.run_vectors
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
