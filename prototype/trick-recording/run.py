"""Record the Magnet Stairs control and named candidate with the existing oracle tools."""

import argparse
import os
import re
import shutil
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
from sm_tools.oracle.shell.record_case import (
    BASELINE,
    INDEX,
    ROOT,
    build,
    capture,
    inputs,
    selected,
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def branch_pads(source, edit):
    samples = source.splitlines(keepends=True)
    start, end = edit["reference_samples"]
    first, stop = edit["edit_samples"]
    require(
        edit["operation"] == "oppose-dominant-horizontal", "unknown input operation"
    )
    require(0 <= start <= first < stop <= end < len(samples), "invalid sample interval")
    axes = [int(word, 16) & 0x300 for word in samples[start:end]]
    direction = 0x200 if axes.count(0x100) >= axes.count(0x200) else 0x100
    changed = 0
    for i in range(first, stop):
        old = int(samples[i], 16)
        new = (old & ~0x300) | direction
        samples[i] = f"{new:04x}\n".encode("ascii")
        changed += new != old
    require(changed == edit["changed_samples"], "edit count differs")
    return b"".join(samples)


def prepare(recipe, folder, source, stock_lock, row):
    candidate = recipe["candidate_row"]
    require(
        re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", candidate) and row != candidate,
        "invalid candidate row",
    )
    lock_text = stock_lock.read_text()
    pins = tomllib.loads(lock_text)
    pin = next(item for item in pins["row"] if item["id"] == row)
    require(
        all(item["id"] != candidate for item in pins["row"]),
        "candidate shadows a stock row",
    )
    require("seed_words" not in pin, "recipe requires an unedited native seed")
    name, number = pin["start"].split(":")
    seed = Path("seeds") / name / f"{int(number):04d}.lss"
    for part, digest in [
        (seed, pin["seed_record"]),
        (seed.with_suffix(".record"), recipe["preceding_record_sha256"]),
    ]:
        require(sha256(source / part) == digest, "native start pin differs")
        (folder / part).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / part, folder / part)
    pad = Path("pads") / f"{row}.pads"
    require(sha256(source / pad) == pin["pads"], "source pad pin differs")
    data = (source / pad).read_bytes()
    require(len(data.splitlines()) == pin["frames"] + 1, "missing preview pad")
    (folder / "pads").mkdir()
    (folder / pad).write_bytes(data)
    edited = folder / "pads" / f"{candidate}.pads"
    edited.write_bytes(branch_pads(data, recipe["edit"]))
    require(
        sha256(edited) == recipe["candidate_pad_sha256"], "candidate pad pin differs"
    )
    header = lock_text.split("bundles =", 1)[0]
    for identity, pad_pin in [(row, pin["pads"]), (candidate, sha256(edited))]:
        header += (
            f'\n[[row]]\nid = "{identity}"\nstart = "{pin["start"]}"\n'
            f'seed_record = "{pin["seed_record"]}"\npads = "{pad_pin}"\nframes = {pin["frames"]}\n'
        )
    lock = folder / "lsnes.toml"
    lock.write_text(header)
    return lock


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
        lock = prepare(recipe, folder, source, stock_lock, row)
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
