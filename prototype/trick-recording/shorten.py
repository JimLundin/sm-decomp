"""Derive and verify a bounded native continuation of the Magnet Stairs landing pair."""

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory, mkdtemp

from run import check_landing
from sm_tools.ci.shell.replay_data import held_installation, installed, sha256
from sm_tools.oracle.shell.native_pair import branch_pads, require
from sm_tools.oracle.shell.recording import ROOT, capture

RECIPE = Path(__file__).with_name("magnet-stairs.toml")
STOCK_LOCK = ROOT / "scenarios/locks/lsnes.toml"


def verified_inputs(pair, recipe):
    source = tomllib.loads(STOCK_LOCK.read_text())
    full = tomllib.loads((pair / "lsnes.toml").read_text())
    control = recipe["control_row"]
    candidate = recipe["candidate_row"]
    stock = next(row for row in source["row"] if row["id"] == control)
    expected = {**stock, "id": candidate, "pads": recipe["candidate_pad_sha256"]}
    require(full["format"] == source["format"], "source lock format differs")
    require(full["oracle"] == source["oracle"], "source oracle differs")
    require(
        {row["id"]: row for row in full["row"]} == {control: stock, candidate: expected}
        and len(full["row"]) == 2,
        "source pair lock differs from pinned recipe",
    )
    require("seed_words" not in stock, "continuation requires an unedited native seed")
    capture_name, index = stock["start"].split(":")
    seed = pair / "seeds" / capture_name / f"{int(index):04d}.lss"
    state = seed.read_bytes()
    require(
        hashlib.sha256(state).hexdigest() == stock["seed_record"],
        "source native seed pin differs",
    )
    require(not seed.with_suffix(".words").exists(), "unexpected source seed edits")
    require(
        sha256(seed.with_suffix(".record")) == recipe["preceding_record_sha256"],
        "source predecessor pin differs",
    )
    pads = {}
    for row in (stock, expected):
        path = pair / "pads" / f"{row['id']}.pads"
        data = path.read_bytes()
        require(
            hashlib.sha256(data).hexdigest() == row["pads"], "source pad pin differs"
        )
        pads[row["id"]] = data
        require(
            len(pads[row["id"]].splitlines()) == row["frames"] + 1,
            "source preview pad missing",
        )
    require(
        branch_pads(pads[control], recipe["edit"]) == pads[candidate],
        "source candidate edits differ",
    )
    return state, pads


def build(tools):
    if tools is not None:
        return tools.resolve()
    target = ROOT / "target"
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
            "oracle",
            "--bin",
            "oracle",
            "--example",
            "compare_rebased",
            "-p",
            "verify",
            "--example",
            "landing_pair",
        ],
        cwd=ROOT,
        check=True,
    )
    return target / "verify"


def checkpoint(folder, state, pads, tools, rom, control, start):
    native = folder / "seeds/short-landing/0000.lss"
    native.parent.mkdir(parents=True)
    with TemporaryDirectory(dir=folder) as temporary:
        workspace = Path(temporary)
        seed = workspace / "base.lss"
        seed.write_bytes(state)
        movie = workspace / f"{control}.pads"
        movie.write_bytes(pads)
        # The native save becomes available on the next step. Both steps use previews.
        capture(
            [
                str(tools / "oracle"),
                "movie",
                str(rom),
                str(movie),
                "--from",
                str(seed),
                "0",
                "--frames",
                str(start + 1),
                "--ladder",
                str(start),
                str(workspace),
                "--streams",
            ],
            temp=workspace,
            row="native checkpoint",
        )
        rung = workspace / control / f"{start:06d}.lss"
        for suffix in (".lss", ".record"):
            shutil.copyfile(rung.with_suffix(suffix), native.with_suffix(suffix))
    return native


def write_inputs(folder, recipe, pads, native, start):
    header = STOCK_LOCK.read_text().split("bundles =", 1)[0]
    event = recipe["event"]
    predicate = event["predicate"]
    text = (
        f'case = "{recipe["case"]}"\n'
        f'control_row = "{recipe["control_row"]}"\n'
        f'candidate_row = "{recipe["candidate_row"]}"\n'
        f'\n[event]\npredicate = "{predicate}"\n'
        f"watch = {event['watch']}\nsequence = {event['sequence']}\n"
    )
    seed_pin = sha256(native)
    (folder / "pads").mkdir()
    for role in ("control", "candidate"):
        identity = recipe[f"{role}_row"]
        last = event[f"{role}_cut"]
        samples = pads[identity].splitlines(keepends=True)
        stop = last + 1
        require(start < stop < len(samples), "cut or preview outside source stream")
        path = folder / "pads" / f"{identity}.pads"
        path.write_bytes(b"".join(samples[start : stop + 1]))
        header += (
            f'\n[[row]]\nid = "{identity}"\nstart = "short-landing:0"\n'
            f'seed_record = "{seed_pin}"\npads = "{sha256(path)}"\n'
            f"frames = {stop - start}\n"
        )
        text += f"{role}_cut = {last - start}\n"
    (folder / "lsnes.toml").write_text(header)
    (folder / "recipe.toml").write_text(text)


def capture_pair(tools, rom, bundle, cache, recipe):
    watch = ",".join(f"{pc:x}" for pc in recipe["event"]["watch"])

    def record(identity):
        with TemporaryDirectory(dir=cache.parent) as temp:
            capture(
                [
                    str(tools / "oracle"),
                    "corpus",
                    str(rom),
                    str(bundle / "lsnes.toml"),
                    str(bundle),
                    "--only",
                    identity,
                    "--cache",
                    str(cache),
                    "--watch-pcs",
                    watch,
                ],
                temp=Path(temp),
                row=identity,
            )

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(record, [recipe["control_row"], recipe["candidate_row"]]))


def run(pair, tools, rom, start):
    recipe = tomllib.loads(RECIPE.read_text())
    first_edit = recipe["edit"]["edit_samples"][0]
    start = first_edit if start is None else start
    require(0 < start <= first_edit, "checkpoint must precede every edited sample")
    state, pads = verified_inputs(pair, recipe)
    tools = build(tools)
    dest = ROOT / "target/recordings"
    dest.mkdir(parents=True, exist_ok=True)
    folder = Path(mkdtemp(prefix="landing-short-", dir=dest))
    print(f"Run directory: {folder}", flush=True)
    control, candidate = recipe["control_row"], recipe["candidate_row"]
    reader = tools / "examples/landing_pair"
    check_landing(
        reader,
        RECIPE,
        pair / "lsnes.toml",
        pair / "cache",
        folder / "source-outcome.toml",
    )
    native = checkpoint(folder, state, pads[control], tools, rom, control, start)
    write_inputs(folder, recipe, pads, native, start)
    capture_pair(tools, rom, folder, folder / "cache", recipe)
    watch = ",".join(f"{pc:x}" for pc in recipe["event"]["watch"])
    predecessor = native.with_suffix(".record")
    subprocess.run(
        [
            tools / "examples/compare_rebased",
            pair,
            folder,
            str(start),
            predecessor,
            control,
            candidate,
            watch,
        ],
        cwd=ROOT,
        check=True,
    )
    check_landing(
        reader,
        folder / "recipe.toml",
        folder / "lsnes.toml",
        folder / "cache",
        folder / "short-outcome.toml",
    )
    equivalence = (
        f"first_original_cut = {start}\n"
        f"checkpoint_steps = {start + 1}\n"
        f"predecessor_original_cut = {start - 1}\n"
        f'predecessor_sha256 = "{sha256(predecessor)}"\n'
        f"control_frames = {recipe['event']['control_cut'] + 1 - start}\n"
        f"candidate_frames = {recipe['event']['candidate_cut'] + 1 - start}\n"
    )
    for role, identity in (("control", control), ("candidate", candidate)):
        equivalence += f"\n[{role}]\n"
        for name in ("lean.bin", "lean.txt", "hits.txt"):
            digest = sha256(folder / "cache" / identity / name)
            equivalence += f'"{name}" = "{digest}"\n'
    (folder / "equivalence.toml").write_text(equivalence)


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--pair", type=Path, required=True, help="full landing pair directory"
    )
    parser.add_argument("--tools", type=Path, help="prebuilt Cargo verify directory")
    parser.add_argument("--start", type=int, help="first original cut to capture")
    args = parser.parse_args()
    with held_installation(installed()) as data:
        require(data is not None, "replay data installation missing")
        run(args.pair.resolve(), args.tools, data / "sm.smc", args.start)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
