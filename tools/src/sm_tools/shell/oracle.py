from argparse import ArgumentParser
from os import environ
from pathlib import Path
from sys import argv, executable, stderr, stdin, stdout
from typing import Final, TypedDict, final

from std.collections import FrozenList, ReadableSequence
from std.result import Err, catching
from std.schema import TomlValue

lazy from sm_tools.oracle.shell import (
    movie_inputs,
    record_caches,
    record_case,
    record_movie,
    relock,
)
lazy from sm_tools.shell.checkout import ROOT
lazy from sm_tools.shell.process import measured, streamed
lazy from sm_tools.shell.repository_data import read, unique_ids

USAGE: Final = "usage: oracle {relock,record-caches,record-case,record-movie,movie-inputs,vary} [ARG ...]"

VARIATION_USAGE: Final = "usage: oracle vary {list,run,reduce} [ARG ...]"
VARIATION: Final = "prototype/trick-recording/variation"


class SavedCases(TypedDict, extra_items=TomlValue):
    cases: FrozenList[str]


@final
class Reduction:
    replay_case: Path | None = None
    replay_bin: Path | None = None
    tools: Path | None = None


def reduction_args(arguments: ReadableSequence[str]) -> ReadableSequence[str]:
    parser = ArgumentParser(prog="oracle vary reduce", add_help=False)
    _ = parser.add_argument("--replay-case", type=Path)
    _ = parser.add_argument("--replay-bin", type=Path)
    _ = parser.add_argument("--tools", type=Path)
    options, _ = parser.parse_known_args(arguments, namespace=Reduction())
    if (
        options.replay_case is None
        or "-h" in arguments
        or "--help" in arguments
    ):
        return arguments
    path = options.replay_case / "case.toml"
    ids = read(path, schema=SavedCases).get("cases")
    if not ids:
        message = f"{path}: no replay cases"
        raise ValueError(message)
    unique_ids(path, ids=ids)
    if options.replay_bin is None or options.tools is not None:
        return arguments
    return (*arguments, "--tools", str(options.replay_bin.parent))


def variation(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["reduce", *args]:
            prepared = catching(OSError, ValueError)(reduction_args)(args)
            if isinstance(prepared, Err):
                _ = stderr.write(f"oracle vary reduce: {prepared.error}\n")
                return 1
            return streamed(
                executable,
                str(ROOT / VARIATION / "reduce_case.py"),
                *prepared.value,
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
