import sys
from typing import Final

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

USAGE: Final = """usage: run list [TEXT] | case ID [ARG ...] | faults [--case ID | --name NAME | build]
           | baseline RECEIPT | played [ROW ...]
           | selected (--rule RULE | --case ID ... | --path FILE) [--jobs N] [--write FILE]
           | witnesses [TEST] | vectors [DOMAIN ...]
           | content"""


def usage(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["--help"] | ["-h"]:
            _ = sys.stdout.write(f"{USAGE}\n")
            return 0
        case _:
            _ = sys.stderr.write(f"{USAGE}\n")
            return 2


def dispatch(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["list", *args]:
            return check_mutants.list_cases(args)
        case ["case", *args] if (
            "--raw" in args or "--help" in args or "-h" in args
        ):
            return replay_selection.case(args)
        case ["faults", *args]:
            return check_mutants.faults(args)
        case ["vectors", *args]:
            return adjusted_vectors_run.run_vectors(args)
        case _:
            return dispatch_installed(arguments)


def dispatch_installed(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["baseline", *args]:
            command = replay_selection.baseline
        case ["case", *args]:
            command = replay_selection.case
        case ["selected", *args]:
            command = replay_selection.selected
        case ["played", *args]:
            command = played_selection.run
        case ["witnesses", *args]:
            command = witnesses.run
        case ["content", *args]:
            command = content.run
        case _:
            return usage(arguments)

    def invoke(environment: ReadableMapping[str, str]) -> int:
        return command(args, environment=environment)

    return replay_data.supplied(invoke)


def main() -> int:
    return dispatch(sys.argv[1:])
