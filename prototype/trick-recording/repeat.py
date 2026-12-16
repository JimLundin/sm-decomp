"""Replay the two short landing streams from their shared native checkpoint."""

import argparse
import os
import subprocess
import sys
import tomllib
from pathlib import Path
from tempfile import mkdtemp

from run import (
    ROOT,
    build,
    build_reader,
    capture_pair,
    check_landing,
    cipher_env,
    held_installation,
    installed,
    require,
)
from shorten import RECIPE, sha256


def repeat(bundle, data):
    recipe_file = bundle / "recipe.toml"
    recipe = tomllib.loads(recipe_file.read_text())
    original = tomllib.loads(RECIPE.read_text())
    frozen = tomllib.loads((bundle / "equivalence.toml").read_text())
    offset = frozen["first_original_cut"]
    require(
        0 < offset <= original["edit"]["edit_samples"][0],
        "checkpoint omits an edited input",
    )
    require(
        frozen["predecessor_original_cut"] == offset - 1,
        "checkpoint predecessor cut differs",
    )
    require(
        sha256(bundle / "seeds/short-landing/0000.record")
        == frozen["predecessor_sha256"],
        "checkpoint predecessor pin differs",
    )
    for role in ("control", "candidate"):
        local_cut = recipe["event"][f"{role}_cut"]
        require(
            recipe[f"{role}_row"] == original[f"{role}_row"], f"{role} identity differs"
        )
        require(
            local_cut + offset == original["event"][f"{role}_cut"]
            and local_cut + 1 == frozen[f"{role}_frames"],
            f"{role} window differs from the qualified window",
        )
    rom = data / "sm.smc"
    cipher_env(rom)
    tools = build()
    reader = build_reader(tools)
    recordings = ROOT / "target/recordings"
    recordings.mkdir(parents=True, exist_ok=True)
    output = Path(mkdtemp(prefix="landing-repeat-", dir=recordings))
    print(f"Run directory: {output}", flush=True)
    cache = output / "cache"
    capture_pair(tools, rom, bundle, cache, recipe)
    for role in ("control", "candidate"):
        row = recipe[f"{role}_row"]
        for file in ("lean.bin", "lean.txt", "hits.txt"):
            require(
                sha256(cache / row / file) == frozen[role][file],
                f"{role} {file} differs from the qualified recording",
            )
    check_landing(
        reader, recipe_file, bundle / "lsnes.toml", cache, output / "outcome.toml"
    )
    print(
        f"Original landing at frame {offset + recipe['event']['control_cut']}, "
        f"edited landing at frame {offset + recipe['event']['candidate_cut']}."
    )
    print(
        f"Matched {frozen['control_frames']} original frames and "
        f"{frozen['candidate_frames']} edited frames."
    )


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path, help="directory produced by shorten.py")
    args = parser.parse_args()
    with held_installation(installed()) as data:
        require(data is not None, "replay data installation missing")
        repeat(args.bundle.resolve(), data)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
