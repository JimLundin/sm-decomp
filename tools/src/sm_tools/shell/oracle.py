from os import environ
from sys import argv, stderr, stdin, stdout
from typing import Final
lazy from collections.abc import Sequence

lazy from sm_tools.oracle.shell import movie_inputs, record_caches, relock

USAGE: Final = "usage: oracle {relock,record-caches,movie-inputs} [ARG ...]"


def dispatch(arguments: Sequence[str]) -> int:
    match arguments:
        case ["relock", *args]:
            return relock.run(args, environment=environ)
        case ["record-caches", *args]:
            return record_caches.batch(
                args, stdin=stdin, environment=record_caches.AMBIENT
            )
        case ["movie-inputs", *args]:
            return movie_inputs.run(args)
        case ["--help"] | ["-h"]:
            _ = stdout.write(f"{USAGE}\n")
            return 0
        case _:
            _ = stderr.write(f"{USAGE}\n")
            return 2


def main() -> int:
    return dispatch(argv[1:])
