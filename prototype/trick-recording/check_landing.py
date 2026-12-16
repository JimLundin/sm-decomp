"""Exercise the landing receipt and its controls against a full recorded pair."""

import argparse
import re
import subprocess
import tomllib
from pathlib import Path
from tempfile import TemporaryDirectory


def replace(text, key, value):
    return re.sub(rf"^{key} = .*$", f"{key} = {value}", text, flags=re.MULTILINE)


def altered_cache(cache, scratch, control, candidate, *, keep_coverage):
    (scratch / control).symlink_to(cache / control)
    row = scratch / candidate
    row.mkdir()
    for filename in ("lean.txt", "lean.bin"):
        (row / filename).symlink_to(cache / candidate / filename)
    if keep_coverage:
        with (cache / candidate / "hits.txt").open() as trace:
            (row / "hits.txt").write_text(trace.readline())
    return scratch


def check(reader, pair, receipts):
    recipe_path = Path(__file__).with_name("magnet-stairs.toml")
    original = recipe_path.read_text()
    recipe = tomllib.loads(original)
    control = recipe["control_row"]
    candidate = recipe["candidate_row"]
    control_cut = recipe["event"]["control_cut"]
    candidate_cut = recipe["event"]["candidate_cut"]
    stock_as_candidate = replace(original, "candidate_row", f'"{control}"')
    entry_only = replace(
        replace(original, "watch", "[0x91f010]"), "sequence", "[0x91f010]"
    )
    reversed_rows = replace(stock_as_candidate, "control_row", f'"{candidate}"')
    reversed_pair = replace(
        replace(reversed_rows, "control_cut", candidate_cut),
        "candidate_cut",
        control_cut,
    )
    # Expected known-case, divergence, criterion, first failure, and observed cuts.
    cases = {
        "recorded-pair": (
            original,
            (True, True, True, None, control_cut, candidate_cut),
        ),
        "stock-as-candidate": (
            stock_as_candidate,
            (True, False, False, "unexpected_cut", control_cut, control_cut),
        ),
        "entry-only": (
            entry_only,
            (False, None, False, "predicate_definition", None, None),
        ),
        "reversed": (
            reversed_pair,
            (False, True, False, "candidate_not_earlier", candidate_cut, control_cut),
        ),
        "missing-watch": (
            original,
            (True, None, False, "missing_watch", control_cut, None),
        ),
        "watched-absent": (
            original,
            (True, None, False, "upright_entry_absent", control_cut, None),
        ),
    }
    receipts.mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, (recipe_text, expected) in cases.items():
        with TemporaryDirectory() as temporary:
            scratch = Path(temporary)
            path = scratch / "recipe.toml"
            path.write_text(recipe_text)
            cache = pair / "cache"
            if name in ("missing-watch", "watched-absent"):
                cache = altered_cache(
                    cache,
                    scratch,
                    control,
                    candidate,
                    keep_coverage=name == "watched-absent",
                )
            run = subprocess.run(
                [reader, path, pair / "lsnes.toml", cache],
                capture_output=True,
                text=True,
                check=False,
            )
        (receipts / f"{name}.toml").write_text(run.stdout)
        expected_exit = 0 if expected[2] else 1
        if run.returncode != expected_exit:
            raise SystemExit(
                f"{name}: expected exit {expected_exit}, got {run.returncode}: {run.stderr}"
            )
        report = tomllib.loads(run.stdout)
        observed = (
            report["known_case_reproduced"],
            report.get("trajectory_diverged"),
            report["criterion_satisfied"],
            report.get("first_failure"),
            report["control"].get("landing", {}).get("cut"),
            report["candidate"].get("landing", {}).get("cut"),
        )
        if observed != expected:
            raise SystemExit(f"{name}: expected {expected}, observed {observed}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pair", type=Path, help="full run.py capture directory")
    parser.add_argument("receipts", type=Path, help="directory for control receipts")
    parser.add_argument(
        "--reader", type=Path, default=Path("target/verify/examples/landing_pair")
    )
    args = parser.parse_args()
    check(args.reader.resolve(), args.pair.resolve(), args.receipts)


if __name__ == "__main__":
    main()
