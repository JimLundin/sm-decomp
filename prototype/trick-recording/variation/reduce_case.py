import argparse
import os
import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from tempfile import mkdtemp

import msgspec
from sm_tools.ci.shell.replay_data import cipher_env, held_installation, installed
from sm_tools.oracle.shell.record_case import ROOT, build
from tomli_w import dumps


@dataclass(frozen=True)
class Window:
    first: int
    last: int


@dataclass(frozen=True)
class Outcome:
    status: str
    field: str | None = None
    cut: int | None = None


@dataclass(frozen=True)
class Trial:
    duration: int
    window: Window
    outcome: Outcome
    folder: Path
    input_sha256: str = ""


@dataclass(frozen=True)
class Reduction:
    failure: Trial
    probes: tuple[Trial, ...]
    stopping_condition: str


class CameraIdentity(msgspec.Struct):
    case: str


class SweepVariant(msgspec.Struct):
    duration: int
    input_sha256: str
    status: str
    field: str | None = None
    cut: int | None = None


class SweepReceipt(msgspec.Struct):
    case: str
    first_cut: int
    last_cut: int
    variant: list[SweepVariant]


def selected_failure(
    path: Path, identity: str, case: str
) -> tuple[SweepVariant, Window]:
    receipt = msgspec.toml.decode(path.read_bytes(), type=SweepReceipt)
    if receipt.case != case:
        raise ValueError("sweep receipt is for a different case")
    rows = [variant for variant in receipt.variant if variant.input_sha256 == identity]
    if len(rows) != 1 or rows[0].status != "difference":
        raise ValueError("variant ID must select a named difference in the receipt")
    return rows[0], Window(receipt.first_cut, receipt.last_cut)


def shrink(
    run: Callable[[int, Window], Trial],
    duration: int,
    window: Window,
    *,
    from_sweep: SweepVariant | None = None,
) -> Reduction:
    if duration < 1 or window.first < 1 or window.last < window.first:
        raise ValueError(
            "reduction needs an edited input and a valid observation window"
        )
    probes: dict[tuple[int, Window], Trial] = {}

    def probe(hold: int, cuts: Window) -> Trial:
        key = (hold, cuts)
        if key not in probes:
            probes[key] = run(hold, cuts)
        return probes[key]

    initial = probe(duration, window)
    expected = initial.outcome
    if from_sweep is not None and (
        initial.input_sha256 != from_sweep.input_sha256
        or expected != Outcome(from_sweep.status, from_sweep.field, from_sweep.cut)
    ):
        raise ValueError(
            "the current replay does not reproduce the selected sweep difference"
        )
    cut = expected.cut
    if (
        expected.status != "difference"
        or not expected.field
        or cut is None
        or not window.first <= cut <= window.last
    ):
        raise ValueError("the input does not give a named mismatch in this window")
    if probe(0, window).outcome.status != "match":
        raise ValueError("the unedited control must match across the original window")

    for start in range(cut, window.first - 1, -1):
        candidate_window = Window(start, cut)
        if (
            probe(duration, candidate_window).outcome == expected
            and probe(0, candidate_window).outcome.status == "match"
        ):
            window = candidate_window
            break

    for hold in range(1, duration + 1):
        candidate = probe(hold, window)
        if candidate.outcome == expected:
            return Reduction(
                candidate,
                tuple(probes.values()),
                "Checked every shorter positive hold at the shortest accepted window for the initial hold. The unedited input matched at that window.",
            )
    raise RuntimeError("the original mismatch disappeared")


def trial_receipt(trial: Trial) -> dict[str, int | str]:
    row: dict[str, int | str] = {
        "duration": trial.duration,
        "first": trial.window.first,
        "last": trial.window.last,
        "status": trial.outcome.status,
        "input_sha256": trial.input_sha256,
    }
    if trial.outcome.field is not None:
        row["field"] = trial.outcome.field
    if trial.outcome.cut is not None:
        row["cut"] = trial.outcome.cut
    return row


def main() -> int:
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from camera_case import RECIPE, check, replay_case

    os.umask(0o077)
    parser = argparse.ArgumentParser(
        description="Minimize a camera replay mismatch and save the short case."
    )
    source_group = parser.add_mutually_exclusive_group(required=True)
    source_group.add_argument(
        "--source", type=Path, help="prepared camera reference directory"
    )
    source_group.add_argument(
        "--replay-case", type=Path, help="previously reduced case directory"
    )
    parser.add_argument("--duration", type=int)
    parser.add_argument("--first", type=int)
    parser.add_argument("--last", type=int)
    parser.add_argument("--from-sweep", type=Path, help="sweep results.toml")
    parser.add_argument(
        "--variant", help="select the failing input SHA-256 from the sweep"
    )
    parser.add_argument(
        "--tools", type=Path, help="directory with built oracle and replay binaries"
    )
    parser.add_argument(
        "--replay-bin", type=Path, help="override the built replay binary"
    )
    args = parser.parse_args()
    if (args.from_sweep is None) != (args.variant is None):
        parser.error("--from-sweep and --variant must be supplied together")
    if args.from_sweep is not None and (
        args.source is None
        or any(value is not None for value in (args.duration, args.first, args.last))
    ):
        parser.error(
            "a sweep failure needs --source and supplies its own hold and window"
        )
    with held_installation(installed()) as data:
        if data is None:
            raise ValueError("replay data installation missing")
        if args.replay_case is not None:
            if args.replay_bin is not None:
                replay = args.replay_bin.resolve()
            else:
                tools = args.tools.resolve() if args.tools else build()
                replay = tools / "replay"
            result = replay_case(args.replay_case.resolve(), data, replay)
            print(
                result.status,
                result.field or "",
                result.cut if result.cut is not None else "",
            )
            return {"match": 0, "difference": 1}.get(result.status, 2)

        selected = None
        if args.from_sweep is not None:
            recipe = msgspec.toml.decode(RECIPE.read_bytes(), type=CameraIdentity)
            selected, window = selected_failure(
                args.from_sweep, args.variant, recipe.case
            )
            duration = selected.duration
        else:
            if any(value is None for value in (args.duration, args.first, args.last)):
                parser.error(
                    "--source needs --duration, --first and --last or a sweep failure"
                )
            duration = args.duration
            window = Window(args.first, args.last)
        tools = args.tools.resolve() if args.tools else build()
        replay = args.replay_bin.resolve() if args.replay_bin else tools / "replay"
        cipher_env(data / "sm.smc")
        scratch = ROOT / "target" / "recordings"
        scratch.mkdir(parents=True, exist_ok=True)
        root = Path(mkdtemp(prefix="reduced-camera-", dir=scratch))
        print(f"Run directory: {root}", flush=True)

        def run(duration: int, window: Window) -> Trial:
            folder = root / f"hold-{duration}-{window.first}-{window.last}"
            result = check(
                args.source.resolve(),
                folder,
                data,
                tools,
                duration,
                window.first,
                window.last,
                replay,
            )
            outcome = Outcome(result.status, result.field, result.cut)
            return Trial(duration, window, outcome, result.folder, result.input_sha256)

        reduced = shrink(run, duration, window, from_sweep=selected)
        destination = root / "case"
        reduced.failure.folder.rename(destination)
        (root / "reduction.toml").write_text(
            dumps(
                {
                    "failure": trial_receipt(reduced.failure),
                    "trial": [trial_receipt(trial) for trial in reduced.probes],
                    "stopping_condition": reduced.stopping_condition,
                }
            )
        )
        print(f"Short replay case: {destination}")
        return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, ValueError) as error:
        print(error, file=sys.stderr)
        raise SystemExit(3) from error
