"""Record the Magnet Stairs control and named candidate with the existing oracle tools."""

import argparse
import os
import subprocess
import sys
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory, mkdtemp

from sm_tools.ci.shell.replay_data import (
    cipher_env,
    held_installation,
    installed,
    sha256,
)
from sm_tools.oracle.shell.native_pair import prepare, require
from sm_tools.oracle.shell.recording import (
    BASELINE,
    INDEX,
    ROOT,
    Segment,
    build,
    capture,
    inputs,
    selected,
)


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


def run(recipe_file, args, data):
    recipe = tomllib.loads(recipe_file.read_text())
    rom = data / "sm.smc"
    cipher_env(rom)
    tools = build()
    row, stock_lock = selected(tools, [recipe["case"]])
    require(row == recipe["control_row"], "source case row differs")
    reader = build_reader(tools)
    dest = ROOT / "target/recordings"
    dest.mkdir(parents=True, exist_ok=True)
    folder = Path(mkdtemp(prefix="landing-pair-", dir=dest))
    print(f"Run directory: {folder}", flush=True)
    with TemporaryDirectory(dir=folder) as temp:
        source = (
            args.bundle.resolve()
            if args.bundle
            else inputs(stock_lock, folder=Path(temp), rom=rom)
        )
        segment = Segment(row=row, lock=stock_lock, data=data, tools=tools, folder=folder)
        lock = prepare(segment, source, recipe, output=folder / "lsnes.toml")
    cache = folder / "cache"
    watch = ",".join(f"{pc:x}" for pc in recipe["event"]["watch"])

    def record(identity):
        command = [
            str(tools / "oracle"),
            "corpus",
            str(rom),
            str(lock),
            str(folder),
            "--only",
            identity,
            "--cache",
            str(cache),
            "--watch-pcs",
            watch,
        ]
        with TemporaryDirectory(dir=folder) as temp:
            capture(command, temp=Path(temp), row=identity)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(record, [row, recipe["candidate_row"]]))
    subprocess.run(
        [
            tools / "replay",
            "check",
            INDEX,
            "--baseline",
            BASELINE,
            "--case",
            recipe["case"],
            "--rom",
            rom,
            "--cache",
            cache,
            "--native",
            data / "native",
            "--bundle",
            folder,
            "--write",
            folder / "control.toml",
        ],
        check=True,
        cwd=ROOT,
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
