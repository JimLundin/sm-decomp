"""Record the Magnet Stairs control and named candidate with the existing oracle tools."""

import argparse
import os
import subprocess
import sys
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

from sm_tools.ci.shell.replay_data import (
    cipher_env,
    held_installation,
    installed,
)
from sm_tools.oracle.core.record_caches import Recording, corpus_command
from sm_tools.oracle.shell.native_pair import prepare
from sm_tools.oracle.shell.recording import (
    ROOT,
    Segment,
    build,
    capture,
    inputs,
    private_run,
    selected,
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def build_reader(tools):
    target = tools.parent
    subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--profile",
            "verify",
            "--target-dir",
            target,
            "-p",
            "verify",
            "--example",
            "landing_pair",
        ],
        cwd=ROOT,
        check=True,
    )
    return tools / "examples/landing_pair"


def check_landing(reader, recipe, lock, cache, destination):
    with destination.open("xb") as receipt:
        subprocess.run([reader, recipe, lock, cache], stdout=receipt, check=True)


def capture_pair(tools, rom, bundle, cache, recipe):
    source = Recording(lock=str(bundle / "lsnes.toml"), bundle=str(bundle), rom=str(rom))
    watches = ",".join(f"{pc:x}" for pc in recipe["event"]["watch"])

    def record(row):
        command = corpus_command(
            [str(tools / "oracle")], recording=source, cache=str(cache), row=row, watches=watches
        )
        with TemporaryDirectory(dir=cache.parent) as temp:
            capture(command, temp=Path(temp), row=row)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(record, [recipe["control_row"], recipe["candidate_row"]]))


def run(recipe_file, args, data):
    recipe = tomllib.loads(recipe_file.read_text())
    rom = data / "sm.smc"
    cipher_env(rom)
    tools = build()
    row, stock_lock = selected(tools, [recipe["case"]])
    require(row == recipe["control_row"], "source case row differs")
    reader = build_reader(tools)
    folder = private_run("landing-pair")
    print(f"Run directory: {folder}", flush=True)
    with TemporaryDirectory(dir=folder) as temp:
        source = (
            args.bundle.resolve()
            if args.bundle
            else inputs(stock_lock, folder=Path(temp), rom=rom)
        )
        segment = Segment(row=row, lock=stock_lock, data=data, tools=tools, folder=folder)
        lock = prepare(segment, source, recipe=recipe, output=folder / "lsnes.toml")
    cache = segment.cache
    capture_pair(tools, rom, folder, cache, recipe)
    require(
        segment.replay([recipe["case"]], bundle=folder, receipt="control.toml") == 0,
        "stock landing replay differs",
    )
    check_landing(reader, recipe_file, lock, cache, folder / "oracle-outcome.toml")
    print((folder / "oracle-outcome.toml").read_text(), end="")


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--bundle", type=Path, help="already unpacked pinned recording inputs"
    )
    parser.add_argument(
        "--recipe", type=Path, default=Path(__file__).with_name("magnet-stairs.toml")
    )
    args = parser.parse_args()
    with held_installation(installed()) as data:
        require(data is not None, "replay data installation missing")
        run(args.recipe.resolve(), args, data)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
