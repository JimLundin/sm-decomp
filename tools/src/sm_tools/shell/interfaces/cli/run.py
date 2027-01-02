import sys
from typing import Final

from std.collections import FrozenList, OrderedMapping, OrderedSequence

lazy from sm_tools.shell.interfaces.ci import (
    content,
    replay_data,
    replay_selection,
    witnesses,
)
lazy from sm_tools.shell.interfaces.cleanroom import adjusted_vectors_run
lazy from sm_tools.shell.interfaces.console import measured
lazy from sm_tools.shell.interfaces.faults import check_mutants
lazy from sm_tools.shell.interfaces.lane import played_selection

USAGE: Final = """usage: run list [TEXT] | case ID [ARG ...] | faults [--case ID | --name NAME | build]
           | baseline RECEIPT | played [ROW ...]
           | selected (--rule RULE | --case ID ... | --path FILE) [--jobs N] [--write FILE]
           | witnesses [TEST] | vectors [DOMAIN ...]
           | content"""


def usage(arguments: OrderedSequence[str]) -> int:
    match arguments:
        case ["--help"] | ["-h"]:
            _ = sys.stdout.write(f"{USAGE}\n")
            return 0
        case _:
            _ = sys.stderr.write(f"{USAGE}\n")
            return 2


def dispatch(arguments: OrderedSequence[str]) -> int:
    args = FrozenList.of(arguments[1:])
    match arguments:
        case ["list", *_]:
            return check_mutants.list_cases(args)
        case ["case", *_] if (
            "--raw" in args or "--help" in args or "-h" in args
        ):
            command = replay_selection.case
        case ["faults", *_]:
            command = check_mutants.faults
        case ["vectors", *_]:
            command = adjusted_vectors_run.run_vectors
        case _:
            return dispatch_installed(arguments)
    action, *_ = arguments
    with measured(f"run {action}", args):
        return command(args)


def dispatch_installed(arguments: OrderedSequence[str]) -> int:
    args = FrozenList.of(arguments[1:])
    match arguments:
        case ["baseline", *_]:
            command = replay_selection.baseline
        case ["case", *_]:
            command = replay_selection.case
        case ["selected", *_]:
            command = replay_selection.selected
        case ["played", *_]:
            command = played_selection.run
        case ["witnesses", *_]:
            command = witnesses.run
        case ["content", *_]:
            command = content.run
        case _:
            return usage(arguments)

    def invoke(environment: OrderedMapping[str, str]) -> int:
        return command(args, environment=environment)

    action, *_ = arguments
    with measured(f"run {action}", args):
        return replay_data.supplied(invoke)


def main() -> int:
    return dispatch(FrozenList.of(sys.argv[1:]))
