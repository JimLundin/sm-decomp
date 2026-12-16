"""Record and compare the divergent Morph Ball camera follow."""

import argparse
import os
import struct
import subprocess
import sys
import tomllib
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory, mkdtemp

from run import (
    BASELINE,
    INDEX,
    ROOT,
    build,
    capture,
    cipher_env,
    held_installation,
    inputs,
    installed,
    prepare,
    require,
    selected,
)
from tomli_w import dumps

# The nine camera fields projected by verify/src/replay/camera.rs.
CAMERA_WORDS = (0x0911, 0x090F, 0x0915, 0x0913, 0x0B10, 0x0B12, 0x0B14, 0x0B16, 0x0DA8)


def toml_hash(data):
    return sha256(data).hexdigest()


def memory_at(directory, cut):
    """Read a lean 2 capture through one frame without exposing its memory."""
    index = directory / "lean.txt"
    blob = (directory / "lean.bin").read_bytes()
    lines = index.read_text().splitlines()
    require(lines[0] == "# sm-decomp record cache lean 2", "unexpected cache format")
    previous = None
    for number, line in enumerate(lines):
        if not line or not line[0].isdigit():
            continue
        frame, offset, length, tag = line.split()
        frame, offset, length = int(frame), int(offset), int(length)
        require(
            blob[offset : offset + 5] == b"SMFL\x01", "unexpected lean frame format"
        )
        layout = offset + 10 + struct.unpack_from("<I", blob, offset + 6)[0]
        lengths = struct.unpack_from("<5I", blob, layout)
        cursor = layout + 20
        end = offset + length
        mode = blob[offset + 5]
        if mode == 0:
            image = bytearray(blob[cursor:end])
        else:
            require(mode == 1 and previous is not None, "invalid lean delta")
            image = previous.copy()
            (count,) = struct.unpack_from("<I", blob, cursor)
            cursor += 4
            position = 0
            for _ in range(count):
                gap, size = struct.unpack_from("<2I", blob, cursor)
                cursor += 8
                position += gap
                image[position : position + size] = blob[cursor : cursor + size]
                cursor += size
                position += size
            require(cursor == end, "lean delta length differs")
        require(len(image) == sum(lengths), "lean memory lengths differ")
        if frame == cut:
            return (
                image,
                lengths[0],
                (lines, number, offset, end, layout + 20, tag),
                blob,
            )
        previous = image
    raise ValueError("camera cut missing from capture")


def project(image):
    return tuple(image[offset : offset + 2] for offset in CAMERA_WORDS)


def replace_observations(directory, captured, stock):
    """Create a negative control by substituting only stock camera words."""
    image, _, (lines, number, offset, end, header, tag), blob = captured
    altered = image.copy()
    for field in CAMERA_WORDS:
        altered[field : field + 2] = stock[field : field + 2]
    require(altered != image, "negative control does not change an observation")
    replacement = (
        blob[offset : offset + 5] + b"\0" + blob[offset + 6 : header] + altered
    )
    frame = lines[number].split()[0]
    lines[number] = f"{frame} {offset} {len(replacement)} {tag}"
    shift = len(replacement) - (end - offset)
    for i in range(number + 1, len(lines)):
        frame, off, length, tag = lines[i].split()
        lines[i] = f"{frame} {int(off) + shift} {length} {tag}"
    directory.mkdir(parents=True)
    (directory / "lean.bin").write_bytes(blob[:offset] + replacement + blob[end:])
    (directory / "lean.txt").write_text("\n".join(lines) + "\n")


def camera_witness(original, identity, row, cut, preceding):
    require(cut > 0, "camera replay needs a preceding cut")
    witness = original["ordinary_witness"]
    return {
        **original,
        "id": identity,
        "row": row,
        "start": {**original["start"], "frame": cut - 1},
        "end": {**original["end"], "cut_inclusive": cut},
        "ordinary_witness": {
            **witness,
            "source": {
                **witness["source"],
                "row": row,
                "cut": cut,
                "preceding_wram_sha256": toml_hash(preceding),
            },
        },
    }


def catalogue(folder, recipe, preceding):
    case = recipe["case"]
    candidate = recipe["candidate_case"]
    cut = recipe["cut"]
    index_data = tomllib.loads(INDEX.read_text())
    original = next(item for item in index_data["case"] if item["id"] == case)
    require(original["row"] == recipe["control_row"], "camera source row differs")
    index_data["case"].append(
        camera_witness(original, candidate, recipe["candidate_row"], cut, preceding)
    )
    index = folder / INDEX.relative_to(ROOT)
    index.parent.mkdir(parents=True)
    index.write_text(dumps(index_data))
    baseline = index.with_name("trial-baseline.toml")
    baseline_data = tomllib.loads(BASELINE.read_text())
    baseline_data["index_sha256"] = toml_hash(index.read_bytes())
    baseline_data["case"].append(
        {
            "id": candidate,
            "claim": "behaviour",
            "expected": {"status": "pass"},
            **recipe["trial_floor"],
        }
    )
    baseline.write_text(dumps(baseline_data))
    return index, baseline


def check_command(replay, folder, data, cache, case):
    index = folder / INDEX.relative_to(ROOT)
    return [
        *replay,
        "check",
        index,
        "--baseline",
        index.with_name("trial-baseline.toml"),
        "--case",
        case,
        "--rom",
        data / "sm.smc",
        "--cache",
        cache,
        "--native",
        data / "native",
        "--bundle",
        folder,
    ]


def run(recipe, args, data):
    rom = data / "sm.smc"
    cipher_env(rom)
    tools = build()
    row, stock_lock = selected(tools, [recipe["case"]])
    require(row == recipe["control_row"], "source case row differs")
    output = ROOT / "target/recordings"
    output.mkdir(parents=True, exist_ok=True)
    folder = Path(mkdtemp(prefix="camera-follow-", dir=output))
    print(f"Run directory: {folder}", flush=True)
    with TemporaryDirectory(dir=folder) as temp:
        source = (
            args.bundle.resolve()
            if args.bundle
            else inputs(stock_lock, folder=Path(temp), rom=rom)
        )
        pair = prepare(recipe, folder, source, stock_lock, row)
    candidate = recipe["candidate_row"]
    lock = folder / stock_lock.relative_to(ROOT)
    lock.parent.mkdir(parents=True)
    lock.write_text(
        stock_lock.read_text()
        + "\n[[row]]\n"
        + pair.read_text().split("\n[[row]]\n")[-1]
    )
    cache = folder / "cache"

    def record(identity):
        command = list(
            map(
                str,
                [
                    tools / "oracle",
                    "corpus",
                    rom,
                    lock,
                    folder,
                    "--only",
                    identity,
                    "--cache",
                    cache,
                ],
            )
        )
        with TemporaryDirectory(dir=folder) as temp:
            capture(command, temp=Path(temp), row=identity)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(record, [row, candidate]))
    cut = recipe["cut"]
    require(recipe["edit"]["edit_samples"][1] < cut - 1, "edit overlaps checked window")
    before, wram_len, _, _ = memory_at(cache / candidate, cut - 1)
    captured = memory_at(cache / candidate, cut)
    stock, _, _, _ = memory_at(cache / row, cut)
    require(project(captured[0]) != project(stock), "camera observations match stock")
    require(
        project(captured[0]) != project(before),
        "camera observations do not change across cut",
    )
    require(
        toml_hash(before[:wram_len]) == recipe["predecessor_wram_sha256"],
        "candidate predecessor pin differs",
    )
    catalogue(folder, recipe, before[:wram_len])
    case = recipe["candidate_case"]

    def check(name, cache_dir, case_id, passing):
        receipt = folder / f"{name}.toml"
        with (folder / f"{name}.log").open("wb") as log:
            result = subprocess.run(
                [
                    *check_command(
                        [tools / "replay"], folder, data, cache_dir, case_id
                    ),
                    "--write",
                    receipt,
                ],
                cwd=folder,
                check=False,
                stdout=log,
                stderr=log,
            )
        require(
            (result.returncode == 0) == passing and receipt.exists(),
            f"{name} replay exit differs",
        )
        result = tomllib.loads(receipt.read_text())["cases"][0]
        if passing:
            require(result["outcome"]["status"] == "pass", f"{name} outcome differs")
        return result

    check("stock", cache, recipe["case"], True)
    positive = check("candidate", cache, case, True)
    bad_cache = folder / "negative-cache"
    replace_observations(bad_cache / candidate, captured, stock)
    failed = check("negative", bad_cache, case, False)
    require(
        failed["outcome"]
        == {
            "status": "difference",
            "field": "camera.view.x.pixel",
            "cut": cut,
        },
        "negative control did not isolate the expected field and cut",
    )
    restored = check("restored", cache, case, True)
    require(restored == positive, "restored replay differs")
    print(
        f"{case} cut {cut}: pass, {positive['counts']['fields']} fields, "
        f"{positive['counts']['null_fields']} null fields, {positive['counts']['null_cuts']} null cuts"
    )
    print(f"Observation SHA-256: {positive['observation_sha256']}")
    print(
        f"Negative: camera.view.x.pixel differs at cut {cut}. Original cache restored the trial result."
    )


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--check",
        type=Path,
        metavar="RUN",
        help="check the one engine step against a prepared recording",
    )
    mode.add_argument(
        "--bundle", type=Path, help="already unpacked pinned recording inputs"
    )
    parser.add_argument(
        "--write",
        type=Path,
        metavar="RECEIPT",
        help="save the result of --check, including a failing result",
    )
    args = parser.parse_args()
    if args.write is not None and args.check is None:
        parser.error("--write requires --check")
    recipe = tomllib.loads(Path(__file__).with_name("camera.toml").read_text())
    with held_installation(installed()) as data:
        require(data is not None, "replay data installation missing")
        if args.check is not None:
            folder = args.check.resolve()
            override = os.environ.get("SM_REPLAY_BIN")
            if override:
                replay = [Path(override).resolve()]
            else:
                replay = [
                    os.environ.get("CARGO") or "cargo",
                    "run",
                    "--quiet",
                    "--locked",
                    "--manifest-path",
                    ROOT / "Cargo.toml",
                    "--profile",
                    "verify",
                    "--package",
                    "verify",
                    "--bin",
                    "replay",
                    "--",
                ]
            command = check_command(
                replay, folder, data, folder / "cache", recipe["candidate_case"]
            )
            if args.write is not None:
                command.extend(["--write", args.write.resolve()])
            return subprocess.run(command, cwd=folder, check=False).returncode
        run(recipe, args, data)
        return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
