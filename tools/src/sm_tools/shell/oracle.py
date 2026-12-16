from os import environ
from sys import argv, executable, stderr, stdin, stdout
from typing import Final

from std.collections import FrozenList, ReadableSequence

lazy from sm_tools.oracle.shell import (
    movie_inputs,
    record_caches,
    record_case,
    relock,
)
lazy from sm_tools.shell.checkout import ROOT
lazy from sm_tools.shell.process import streamed

VARIATION: Final = "prototype/trick-recording/variation"
USAGE: Final = "usage: oracle {relock,record-caches,record-case,vary,movie-inputs} [ARG ...]"


def variation(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["reduce", *args]:
            return streamed(
                executable, str(ROOT / VARIATION / "reduce_case.py"), *args
            )
        case _:
            return streamed(
                executable, str(ROOT / VARIATION / "sweep.py"), *arguments
            )


def dispatch(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["vary", *args]:
            return variation(args)
        case ["relock", *args]:
            return relock.run(args, environment=environ)
        case ["record-case", *args]:
            return record_case.run(args)
        case ["record-caches", *args]:
            return record_caches.batch(
                args, stdin=stdin, environment=record_caches.AMBIENT
            )
        case ["movie-inputs", *args]:
            return movie_inputs.run(args)
        case ["--help"] | ["-h"]:
            stream, status = stdout, 0
        case _:
            stream, status = stderr, 2
    _ = stream.write(f"{USAGE}\n")
    return status


def main() -> int:
    return dispatch(argv[1:])
