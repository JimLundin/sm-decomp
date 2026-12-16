from os import environ
from sys import argv, stderr, stdin, stdout
from typing import Final

from std.collections import FrozenList, ReadableSequence

lazy from sm_tools.oracle.shell import (
    movie_inputs,
    record_caches,
    record_case,
    record_movie,
    relock,
)

USAGE: Final = "usage: oracle {relock,record-caches,record-case,record-movie,movie-inputs} [ARG ...]"


def dispatch(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["relock", *args]:
            return relock.run(args, environment=environ)
        case ["record-case", *args]:
            command = record_case.run
        case ["record-movie", *args]:
            command = record_movie.run
        case ["record-caches", *args]:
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
    return command(args)


def main() -> int:
    return dispatch(argv[1:])
