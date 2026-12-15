import sys
from typing import Final, Protocol

from std.collections import FrozenList, ReadableMapping, ReadableSequence

lazy from sm_tools.ci.shell import (
    content,
    replay_data,
    replay_selection,
    witnesses,
)
lazy from sm_tools.cleanroom.shell import adjusted_vectors_run
lazy from sm_tools.faults.shell import check_mutants
lazy from sm_tools.lane.shell import played_selection

USAGE: Final = """usage: run baseline RECEIPT | case ID [ARG ...] | played [ROW ...]
           | witnesses [TEST] | faults [build] | vectors [DOMAIN ...]
           | content"""


class Command(Protocol):
    def __call__(
        self,
        args: ReadableSequence[str],
        /,
        *,
        environment: ReadableMapping[str, str],
    ) -> int: ...


def supplied(command: Command, args: ReadableSequence[str]) -> int:
    def invoke(environment: ReadableMapping[str, str]) -> int:
        return command(args, environment=environment)

    return replay_data.supplied(invoke)


def dispatch(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["baseline", *args]:
            command = replay_selection.baseline
        case ["case", *args] if "--raw" in args:
            return replay_selection.case(args)
        case ["case", *args]:
            command = replay_selection.case
        case ["played", *args]:
            command = played_selection.run
        case ["witnesses", *args]:
            command = witnesses.run
        case ["faults", *args]:
            return check_mutants.faults(args)
        case ["vectors", *args]:
            return adjusted_vectors_run.run_vectors(args)
        case ["content", *args]:
            command = content.run
        case ["--help"] | ["-h"]:
            _ = sys.stdout.write(f"{USAGE}\n")
            return 0
        case _:
            _ = sys.stderr.write(f"{USAGE}\n")
            return 2

    return supplied(command, args)


def main() -> int:
    return dispatch(sys.argv[1:])
