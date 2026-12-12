import os
import sys
lazy from collections.abc import Sequence

lazy from sm_tools.oracle.shell import movie_inputs, record_caches, relock

USAGE = "usage: oracle {relock,record-caches,movie-inputs} [ARG ...]"


def dispatch(arguments: Sequence[str]) -> int:
    match arguments:
        case ["relock", *args]:
            return relock.run(args, os.environ)
        case ["record-caches", *args]:
            return record_caches.batch(args, sys.stdin, record_caches.AMBIENT)
        case ["movie-inputs", *args]:
            return movie_inputs.run(args)
        case ["--help"] | ["-h"]:
            _ = sys.stdout.write(f"{USAGE}\n")
            return 0
        case _:
            _ = sys.stderr.write(f"{USAGE}\n")
            return 2


def main() -> int:
    return dispatch(sys.argv[1:])
