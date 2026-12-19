from os import environ
from sys import argv, executable, stderr, stdin, stdout
from typing import Final

from std.collections import FrozenList, ReadableSequence

lazy from sm_tools.oracle.shell import (
    movie_inputs,
    record_caches,
    record_case,
    record_movie,
    relock,
)
lazy from sm_tools.shell.checkout import ROOT
lazy from sm_tools.shell.process import measured, streamed

USAGE: Final = "usage: oracle {relock,record-caches,record-case,record-movie,movie-inputs,vary} [ARG ...]"

VARIATION_USAGE: Final = "usage: oracle vary {list,run,reduce} [ARG ...]"
VARIATION: Final = "prototype/trick-recording/variation"


def variation(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["reduce", *args]:
            return streamed(
                executable, str(ROOT / VARIATION / "reduce_case.py"), *args
            )
        case ["list" | "run", *_]:
            return streamed(
                executable, str(ROOT / VARIATION / "sweep.py"), *arguments
            )
        case ["--help"] | ["-h"]:
            _ = stdout.write(f"{VARIATION_USAGE}\n")
            return 0
        case _:
            _ = stderr.write(f"{VARIATION_USAGE}\n")
            return 2


def dispatch(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["vary", *args]:
            with measured("oracle vary", args):
                return variation(args)
        case ["relock", *args]:
            with measured("oracle relock", args):
                return relock.run(args, environment=environ)
        case ["record-case", *args]:
            command = record_case.run
        case ["record-movie", *args]:
            command = record_movie.run
        case ["record-caches", *args]:
            with measured("oracle record-caches", args):
                return record_caches.batch(
                    args, stdin=stdin, environment=record_caches.AMBIENT
                )
        case ["movie-inputs", *args]:
            command = movie_inputs.run
        case ["--help"] | ["-h"]:
            _ = stdout.write(f"{USAGE}\n")
            return 0
        case _:
            _ = stderr.write(f"{USAGE}\n")
            return 2
    action, *_ = arguments
    with measured(f"oracle {action}", args):
        return command(args)


def main() -> int:
    return dispatch(argv[1:])
