from argparse import ArgumentParser
from pathlib import Path
from shlex import join
from subprocess import CalledProcessError
from sys import stderr, stdout
from typing import Final, final

from std.collections import FrozenList, FrozenOrderedSet, ReadableSequence
from std.result import Err, catching

from sm_tools.ci.shell.replay_data import (
    cipher_env,
    held_installation,
    installed,
)
from sm_tools.oracle.shell import record_camera, record_moonfall
from sm_tools.oracle.shell.recording import (
    Segment,
    build,
    inputs,
    private_run,
    selected,
)
from sm_tools.shell.io import resolved, temporary_directory
from sm_tools.shell.repository_data import read

MOVIE_CASE: Final = "movement/ceres-moonfall"


@final
class Arguments:
    cases: ReadableSequence[str] = FrozenList()
    bundle: Path | None = None
    camera: Path | None = None
    pads: Path | None = None
    movie: Path | None = None


def print_invocation(options: Arguments) -> None:
    bundle, camera, pads = options.bundle, options.camera, options.pads
    extra = ("--bundle", str(resolved(bundle))) if bundle else ()
    camera_args = ("--camera", str(resolved(camera))) if camera else ()
    pads_args = ("--pads", str(resolved(pads))) if pads else ()
    invocation = join((
        "uv",
        "run",
        "--locked",
        "--project",
        "tools",
        "oracle",
        "record-case",
        *options.cases,
        *extra,
        *camera_args,
        *pads_args,
    ))
    _ = stdout.write(f"Reproduce: {invocation}\n")


def record_selected(options: Arguments, *, data: Path | None) -> int:
    if data is None:
        message = "Install replay data or set SM_REPLAY_DATA"
        raise ValueError(message)
    if options.movie is not None:
        return record_moonfall.record(options.movie, data=data)
    cases = FrozenList(FrozenOrderedSet(options.cases))
    rom = data / "sm.smc"
    _ = cipher_env(rom)
    tools = build()
    row, lock = selected(tools, cases)
    folder = private_run(row)
    segment = Segment(row=row, lock=lock, data=data, tools=tools, folder=folder)
    print_invocation(options)
    with temporary_directory(parent=folder) as temp:
        source = (
            resolved(options.bundle)
            if options.bundle
            else inputs(lock, folder=temp, rom=rom)
        )
        if options.camera is not None:
            recipe = read(options.camera, schema=record_camera.Recipe)
            if FrozenList(cases) != FrozenList((recipe.get("case"),)):
                message = "Select the camera recipe's control case"
                raise ValueError(message)
            return record_camera.record(
                segment, source, recipe=recipe, pads=options.pads
            )
        _ = segment.record(bundle=source, temp=temp)
        return segment.replay(cases, bundle=source, receipt="receipt.toml")


def run(args: ReadableSequence[str]) -> int:
    parser = ArgumentParser(prog="oracle record-case")
    _ = parser.add_argument("cases", nargs="+", metavar="CASE")
    _ = parser.add_argument(
        "--bundle",
        type=Path,
        help="use a previously unpacked recording input bundle",
    )
    _ = parser.add_argument("--camera", type=Path, metavar="RECIPE")
    _ = parser.add_argument("--pads", type=Path)
    _ = parser.add_argument(
        "--movie",
        type=Path,
        metavar="MOVIE",
        help=f"record {MOVIE_CASE} from its published movie",
    )
    options = parser.parse_args(args, namespace=Arguments())
    if options.movie is not None:
        if any(
            path is not None
            for path in (options.camera, options.bundle, options.pads)
        ):
            parser.error(
                "--movie cannot be combined with --camera, --bundle, or --pads"
            )
        if FrozenList(options.cases) != FrozenList((MOVIE_CASE,)):
            parser.error(f"--movie requires exactly one case, {MOVIE_CASE}")
    elif MOVIE_CASE in options.cases:
        parser.error(f"{MOVIE_CASE} requires --movie")
    if options.pads is not None and options.camera is None:
        parser.error("--pads requires --camera")
    with held_installation(installed()) as data:
        result = catching(OSError, ValueError, CalledProcessError)(
            record_selected
        )(options, data=data)
    if isinstance(result, Err):
        _ = stderr.write(f"record-case: {result.error}\n")
        return 1
    return result.value
