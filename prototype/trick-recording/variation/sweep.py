import argparse
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict
from functools import partial
from pathlib import Path
from tempfile import mkdtemp

import msgspec
from plan import read_plan, variants
from sm_tools.ci.shell.replay_data import (
    cipher_env,
    held_installation,
    installed,
)
from sm_tools.oracle.shell.recording import build
from sm_tools.shell.checkout import ROOT
from tomli_w import dumps


class Edit(msgspec.Struct):
    edit_samples: tuple[int, int]
    operation: str


class Recipe(msgspec.Struct):
    case: str
    edit: Edit


def case_for(identity):
    import camera_case

    camera = camera_case.recipe()
    if camera["case"] == identity:
        edit = camera_case.edit_for(camera)
        validate_window = partial(
            camera_case.validate_window,
            edit=edit["edit_samples"],
            frames=camera_case.source_row(camera)["frames"],
        )
        return camera_case, 0, edit["edit_samples"], edit["operation"], validate_window

    path = Path(__file__).resolve().parents[1] / "magnet-stairs.toml"
    stairs = msgspec.toml.decode(path.read_bytes(), type=Recipe)
    if stairs.case == identity:
        import stair_case

        return (
            stair_case,
            stairs.edit.edit_samples[0],
            stairs.edit.edit_samples,
            stairs.edit.operation,
            stair_case.validate_window,
        )
    raise ValueError(f"No variation adapter for case {identity}")


def checked_row(check, root, variant):
    result = check(root / variant.id, variant.duration)
    if isinstance(result, dict):
        row = result.copy()
    else:
        row = {
            name: value
            for name in (
                "status",
                "input_sha256",
                "reference_sha256",
                "recording_sha256",
                "cut",
                "field",
                "reason",
            )
            if (value := getattr(result, name)) is not None
        }
        row["original"] = result.original
        row["cuts"] = [
            {k: v for k, v in asdict(cut).items() if v is not None}
            for cut in result.cuts
        ]
    if (
        row["status"]
        not in {"match", "difference", "unsupported", "insufficient-evidence"}
        or row["input_sha256"] != variant.id
    ):
        raise ValueError(
            "Case result disagrees with the selected input or verdict contract"
        )
    return {"duration": variant.duration, **row}


def execute(args):
    plan = read_plan(args.plan)
    adapter, origin, editable, operation, validate_window = case_for(plan.case)
    source = args.source.resolve()
    stock, edited = adapter.inputs(source)
    rows = list(
        variants(
            plan,
            stock,
            edited,
            origin=origin,
            editable=editable,
            operation=operation,
        )
    )
    for duration in plan.durations:
        validate_window(duration, plan.first_cut, plan.last_cut)
    if args.variant:
        rows = [row for row in rows if row.id == args.variant]
        if not rows:
            raise ValueError("Variant ID does not occur in the plan")
    if args.action == "list":
        print("hold  input SHA-256")
        for row in rows:
            print(f"{row.duration:4}  {row.id}")
        return 0
    if args.landing_evidence is not None and adapter.__name__ != "stair_case":
        raise ValueError("Landing evidence is only available for the stairs plan")
    if args.jobs < 1:
        raise ValueError("Worker count must be positive")
    tools = args.tools.resolve() if args.tools else build()
    if not args.tools and adapter.__name__ == "stair_case":
        from run import build_reader

        build_reader(tools)
    recordings = ROOT / "target/recordings"
    recordings.mkdir(mode=0o700, parents=True, exist_ok=True)
    root = Path(mkdtemp(prefix="variations-", dir=recordings))
    print(f"Run directory: {root}", flush=True)
    with held_installation(installed()) as data:
        if data is None:
            raise ValueError("Replay data installation unavailable")
        cipher_env(data / "sm.smc")

        if adapter.__name__ == "stair_case":
            binding = None
            if args.landing_evidence is not None:
                from stair_native import Evidence, build_comparator

                binding = Evidence.from_generated(args.landing_evidence.resolve())
                if args.tools is None:
                    build_comparator(tools)
            replay = args.replay.resolve() if args.replay else tools / "replay"
            control = adapter.prepare_control(
                source, root / "stock", data, tools, stock, edited
            )

            def compare(folder, duration):
                observed = adapter.check(
                    control,
                    folder,
                    data,
                    tools,
                    duration,
                    plan.first_cut,
                    plan.last_cut,
                )
                if binding is None:
                    return observed
                return binding.compare(
                    folder, observed, duration, plan.last_cut, data, tools, replay
                )
        else:

            def compare(folder, duration):
                return adapter.check(
                    source,
                    folder,
                    data,
                    tools,
                    duration,
                    plan.first_cut,
                    plan.last_cut,
                    args.replay,
                )

        with ThreadPoolExecutor(min(args.jobs, len(rows))) as workers:
            results = list(
                workers.map(lambda variant: checked_row(compare, root, variant), rows)
            )
    receipt = {
        "case": plan.case,
        "first_cut": plan.first_cut,
        "last_cut": plan.last_cut,
        "variant": results,
    }
    (root / "results.toml").write_text(dumps(receipt))
    for row in results:
        fact = row.get("field", row.get("observation", ""))
        frame = row.get("cut", row.get("landing_frame", ""))
        print(row["duration"], row["status"], fact, frame, row.get("reason", ""))
    if any(row["status"] == "difference" for row in results):
        return 1
    return (
        2
        if any(
            row["status"] in {"unsupported", "insufficient-evidence"} for row in results
        )
        else 0
    )


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(
        description="Enumerate or run short replay variations."
    )
    parser.add_argument("action", choices=("list", "run"))
    parser.add_argument("plan", type=Path, help="variation plan TOML")
    parser.add_argument("source", type=Path, help="prepared recording directory")
    parser.add_argument("--variant", help="select one complete input SHA-256 from list")
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument(
        "--tools", type=Path, help="use this prebuilt verify profile directory"
    )
    parser.add_argument(
        "--replay", type=Path, help="select the production replay binary"
    )
    parser.add_argument(
        "--landing-evidence", type=Path, help="output directory from normalize_cut31.py"
    )
    try:
        return execute(parser.parse_args())
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(3, f"{error}\n")


if __name__ == "__main__":
    sys.exit(main())
