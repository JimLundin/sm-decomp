from pathlib import Path
from shlex import join
from subprocess import CalledProcessError
from sys import stderr, stdout
from typing import Annotated, Final, final

import standards_cli.arguments
from standards_cli.schema import Help, Positional
from std.collections import FrozenList, FrozenOrderedSet, OrderedSequence
from std.record import record
from std.result import Err, catching

from sm_tools.shell.application.io import resolved, temporary_directory
from sm_tools.shell.application.repository_data import read
from sm_tools.shell.interfaces.ci.replay_data import (
    cipher_env,
    held_installation,
    installed,
)
from sm_tools.shell.interfaces.oracle import record_camera, record_moonfall
from sm_tools.shell.interfaces.oracle.recording import (
    Segment,
    build,
    inputs,
    private_run,
    selected,
)

MOVIE_CASE: Final = "movement/ceres-moonfall"


@final
@record
class Arguments:
    cases: Annotated[FrozenList[str], Positional(metavar="CASE")]
    bundle: Annotated[
        Path | None,
        Help(text="use a previously unpacked recording input bundle"),
    ] = None
    camera: Annotated[Path | None, Help(metavar="RECIPE")] = None
    pads: Path | None = None
    movie: Annotated[
        Path | None,
        Help(
            metavar="MOVIE",
            text=f"record {MOVIE_CASE} from its published movie",
        ),
    ] = None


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
    cases = FrozenOrderedSet(options.cases)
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
            if cases != FrozenOrderedSet((recipe.get("case"),)):
                message = "Select the camera recipe's control case"
                raise ValueError(message)
            return record_camera.record(
                segment, source, recipe=recipe, pads=options.pads
            )
        _ = segment.record(bundle=source, temp=temp)
        return segment.replay(cases, bundle=source, receipt="receipt.toml")


def arguments(args: OrderedSequence[str]) -> Arguments:
    parser = standards_cli.arguments.build(
        Arguments, program="oracle record-case"
    )
    options = parser.parse(args)
    if options.movie is not None:
        if any(
            path is not None
            for path in (options.camera, options.bundle, options.pads)
        ):
            parser.program.error(
                "--movie cannot be combined with --camera, --bundle, or --pads"
            )
        if options.cases != FrozenList((MOVIE_CASE,)):
            parser.program.error(
                f"--movie requires exactly one case, {MOVIE_CASE}"
            )
    elif MOVIE_CASE in options.cases:
        parser.program.error(f"{MOVIE_CASE} requires --movie")
    if options.pads is not None and options.camera is None:
        parser.program.error("--pads requires --camera")
    return options


def run(args: OrderedSequence[str]) -> int:
    options = arguments(args)
    with held_installation(installed()) as data:
        result = catching(OSError, ValueError, CalledProcessError)(
            record_selected
        )(options, data=data)
    match result:
        case Err():
            _ = stderr.write(f"record-case: {result.error}\n")
            return 1
        case _:
            return result.value
