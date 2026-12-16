from argparse import ArgumentParser
from pathlib import Path
from shlex import join
from subprocess import CalledProcessError
from sys import stderr, stdout
from tempfile import TemporaryDirectory
from typing import final

from std.collections import FrozenList, FrozenOrderedSet, ReadableSequence
from std.result import Err, catching

from sm_tools.ci.shell.replay_data import (
    cipher_env,
    held_installation,
    installed,
)
from sm_tools.oracle.shell import record_camera
from sm_tools.oracle.shell.recording import (
    Segment,
    build,
    inputs,
    private_run,
    selected,
)
from sm_tools.shell.repository_data import read


@final
class Arguments:
    cases: ReadableSequence[str] = FrozenList()
    bundle: Path | None = None
    camera: Path | None = None
    pads: Path | None = None


def print_invocation(
    cases: ReadableSequence[str],
    *,
    bundle: Path | None,
    camera: Path | None,
    pads: Path | None,
) -> None:
    extra = ("--bundle", str(bundle.resolve())) if bundle else ()
    camera_args = ("--camera", str(camera.resolve())) if camera else ()
    pads_args = ("--pads", str(pads.resolve())) if pads else ()
    invocation = join((
        "uv",
        "run",
        "--locked",
        "--project",
        "tools",
        "oracle",
        "record-case",
        *cases,
        *extra,
        *camera_args,
        *pads_args,
    ))
    _ = stdout.write(f"Reproduce: {invocation}\n")


def record_selected(
    cases: ReadableSequence[str],
    *,
    data: Path | None,
    bundle: Path | None,
    camera: Path | None,
    pads: Path | None,
) -> int:
    if data is None:
        message = "Install replay data or set SM_REPLAY_DATA"
        raise ValueError(message)
    rom = data / "sm.smc"
    _ = cipher_env(rom)
    tools = build()
    row, lock = selected(tools, cases)
    folder = private_run(row)
    segment = Segment(row=row, lock=lock, data=data, tools=tools, folder=folder)
    print_invocation(cases, bundle=bundle, camera=camera, pads=pads)
    with TemporaryDirectory(dir=folder) as directory:
        temp = Path(directory)
        source = (
            bundle.resolve() if bundle else inputs(lock, folder=temp, rom=rom)
        )
        if camera is not None:
            recipe = read(camera, schema=record_camera.Recipe)
            if FrozenList(cases) != FrozenList((recipe.get("case"),)):
                message = "Select the camera recipe's control case"
                raise ValueError(message)
            return record_camera.record(
                segment, source, recipe=recipe, pads=pads
            )
        segment.record(lock=lock, bundle=source, temp=temp, row=row)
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
    options = parser.parse_args(args, namespace=Arguments())
    if options.pads is not None and options.camera is None:
        parser.error("--pads requires --camera")
    with held_installation(installed()) as data:
        result = catching(OSError, ValueError, CalledProcessError)(
            record_selected
        )(
            FrozenList(FrozenOrderedSet(options.cases)),
            data=data,
            bundle=options.bundle,
            camera=options.camera,
            pads=options.pads,
        )
    if isinstance(result, Err):
        _ = stderr.write(f"record-case: {result.error}\n")
        return 1
    return result.value
