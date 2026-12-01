import sys
lazy from collections.abc import Sequence

lazy from sm_tools.ci.shell import content, witnesses
lazy from sm_tools.cleanroom.shell import adjusted_vectors_run
lazy from sm_tools.lane.shell import played_selection

USAGE = """usage: run played [ROW ...] | witnesses [TEST] | vectors [DOMAIN ...] | content"""


def dispatch(arguments: Sequence[str]) -> int:
    match arguments:
        case ["played", *args]:
            command = played_selection.run
        case ["witnesses", *args]:
            command = witnesses.run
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
