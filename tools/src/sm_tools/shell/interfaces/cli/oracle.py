from os import environ
from pathlib import Path
from sys import argv, stderr, stdin, stdout
from typing import Final, final

import standards_cli.arguments
from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence
from std.record import record
from std.result import Err, catching

from sm_tools.shell.application.io import user_home
lazy from sm_tools.shell.application.io import is_file
lazy from sm_tools.shell.application.process import python_script
lazy from sm_tools.shell.interfaces.console import measured
lazy from sm_tools.shell.interfaces.oracle import (
    movie_inputs,
    record_caches,
    record_case,
    record_movie,
    relock,
    saved_replay,
)

USAGE: Final = "usage: oracle {relock,record-caches,record-case,record-movie,movie-inputs,vary} [ARG ...]"

VARIATION_USAGE: Final = "usage: oracle vary {list,run,reduce} [ARG ...]"


@final
@record
class Reduction:
    replay_case: Path
    replay_bin: Path | None = None
    tools: Path | None = None


def reduce_saved(arguments: OrderedSequence[str]) -> int:
    parser = standards_cli.arguments.build(
        Reduction, program="oracle vary reduce"
    )
    options = parser.parse(arguments)
    match result := catching(OSError, ValueError)(saved_replay.check)(
        options.replay_case, binary=options.replay_bin, tools=options.tools
    ):
        case Err():
            _ = stderr.write(f"oracle vary reduce: {result.error}\n")
            return 1
        case _:
            return result.value


def local_variation(script: str, arguments: OrderedSequence[str]) -> int:
    data = Path(environ.get("XDG_DATA_HOME") or user_home() / ".local/share")
    driver = data / "sm-decomp/variation" / script
    if not data.is_absolute() or not is_file(driver):
        _ = stderr.write(
            f"oracle vary: local recorder missing at {driver}\nReplay a saved case with oracle vary reduce --replay-case DIR.\n"
        )
        return 2
    return python_script(driver, *arguments)


def variation(arguments: OrderedSequence[str]) -> int:
    args = FrozenList.of(arguments[1:])
    match arguments:
        case ["reduce", *_]:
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


def dispatch(arguments: OrderedSequence[str]) -> int:
    args = FrozenList.of(arguments[1:])
    match arguments:
        case ["vary", *_]:
            with measured("oracle vary", args):
                return variation(args)
        case ["relock", *_]:
            with measured("oracle relock", args):
                return relock.run(
                    args, environment=FrozenOrderedDict.of(environ)
                )
        case ["record-case", *_]:
            command = record_case.run
        case ["record-movie", *_]:
            command = record_movie.run
        case ["record-caches", *_]:
            with measured("oracle record-caches", args):
                return record_caches.batch(
                    args, stdin=stdin, environment=record_caches.AMBIENT
                )
        case ["movie-inputs", *_]:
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
    return dispatch(FrozenList.of(argv[1:]))
