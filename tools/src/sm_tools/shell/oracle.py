from argparse import ArgumentParser
from os import environ
from pathlib import Path
from sys import argv, executable, stderr, stdin, stdout
from typing import Final, final

from std.collections import FrozenList, ReadableSequence
from std.result import Err, catching

lazy from sm_tools.oracle.shell import (
    movie_inputs,
    record_caches,
    record_case,
    record_movie,
    relock,
    saved_replay,
)
lazy from sm_tools.shell.io import is_file
lazy from sm_tools.shell.process import measured, streamed

USAGE: Final = "usage: oracle {relock,record-caches,record-case,record-movie,movie-inputs,vary} [ARG ...]"

VARIATION_USAGE: Final = "usage: oracle vary {list,run,reduce} [ARG ...]"


@final
class Reduction:
    replay_case: Path = Path()
    replay_bin: Path | None = None
    tools: Path | None = None


def reduce_saved(arguments: ReadableSequence[str]) -> int:
    parser = ArgumentParser(prog="oracle vary reduce", allow_abbrev=False)
    _ = parser.add_argument("--replay-case", type=Path, required=True)
    _ = parser.add_argument("--replay-bin", type=Path)
    _ = parser.add_argument("--tools", type=Path)
    options = parser.parse_args(arguments, namespace=Reduction())
    result = catching(OSError, ValueError)(saved_replay.check)(
        options.replay_case, binary=options.replay_bin, tools=options.tools
    )
    if isinstance(result, Err):
        _ = stderr.write(f"oracle vary reduce: {result.error}\n")
        return 1
    return result.value


def local_variation(script: str, arguments: ReadableSequence[str]) -> int:
    data = Path(environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
    driver = data / "sm-decomp/variation" / script
    if not data.is_absolute() or not is_file(driver):
        _ = stderr.write(
            f"oracle vary: local recorder missing at {driver}\nReplay a saved case with oracle vary reduce --replay-case DIR.\n"
        )
        return 2
    return streamed(executable, str(driver), *arguments)


def variation(arguments: ReadableSequence[str]) -> int:
    match FrozenList(arguments):
        case ["reduce", *args]:
            if not args or any(
                arg in {"--replay-case", "-h", "--help"}
                or arg.startswith("--replay-case=")
                for arg in args
            ):
                return reduce_saved(args)
            return local_variation("reduce_case.py", args)
        case ["list" | "run", *_]:
            return local_variation("sweep.py", arguments)
        case ["--help"] | ["-h"]:
            _ = stdout.write(
                f"""{VARIATION_USAGE}
  reduce --replay-case DIR [--replay-bin FILE] [--tools DIR]
  Input sweeps and live reduction require the local recorder.
"""
            )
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
