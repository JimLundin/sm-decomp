import argparse
import os
import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from tempfile import mkdtemp

from plan import read_plan, variants
from sm_tools.ci.shell.replay_data import cipher_env, held_installation, installed
from sm_tools.oracle.shell.record_case import ROOT, build
from sweep import case_for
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
    changes: dict[int, dict[str, str]]
    reason: str | None = None


@dataclass(frozen=True)
class Reduction:
    failure: Trial
    probes: tuple[Trial, ...]
    stopping_condition: str


def shrink(
    run: Callable[[int, Window], Trial],
    duration: int,
    window: Window,
    holds: tuple[int, ...],
) -> Reduction:
    if (
        duration < 1
        or duration not in holds
        or window.first < 1
        or window.last < window.first
    ):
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
    cut = expected.cut
    if (
        expected.status != "difference"
        or not expected.field
        or cut is None
        or not window.first <= cut <= window.last
    ):
        raise ValueError("the input does not give a named mismatch in this window")
    event = initial.changes.get(cut, {}).get(expected.field)
    if event is None:
        raise ValueError("the named mismatch has no original-game transition")
    control = probe(0, window)
    if (
        control.outcome == expected
        or control.changes.get(cut, {}).get(expected.field) == event
        or cut not in control.changes
    ):
        raise ValueError(
            "the original transition must be distinct from the unedited control"
        )

    def preserves(trial: Trial) -> bool:
        return (
            trial.outcome == expected
            and trial.changes.get(cut, {}).get(expected.field) == event
        )

    for start in range(cut, window.first - 1, -1):
        candidate_window = Window(start, cut)
        if preserves(probe(duration, candidate_window)):
            window = candidate_window
            break

    for hold in sorted({hold for hold in holds if 0 < hold <= duration}):
        candidate = probe(hold, window)
        if preserves(candidate):
            return Reduction(
                candidate,
                tuple(probes.values()),
                "Shortest retained observation window for the initial hold. "
                "Every shorter positive hold in the plan was tried at that window.",
            )
    raise RuntimeError("the original mismatch disappeared")


def trial_receipt(trial: Trial) -> dict[str, object]:
    row: dict[str, object] = {
        "duration": trial.duration,
        "first": trial.window.first,
        "last": trial.window.last,
        "status": trial.outcome.status,
    }
    if trial.outcome.field is not None:
        row["field"] = trial.outcome.field
    if trial.outcome.cut is not None:
        row["cut"] = trial.outcome.cut
    if trial.reason is not None:
        row["reason"] = trial.reason
    row["original"] = [
        {"cut": cut, "changes": fields} for cut, fields in trial.changes.items()
    ]
    return row


def main() -> int:
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from camera_case import check, replay_case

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
    parser.add_argument(
        "--plan", type=Path, default=Path(__file__).with_name("camera.toml")
    )
    parser.add_argument("--duration", type=int, default=44)
    parser.add_argument("--first", type=int, default=1232)
    parser.add_argument("--last", type=int, default=1233)
    parser.add_argument(
        "--tools", type=Path, help="directory with built oracle and replay binaries"
    )
    parser.add_argument(
        "--replay-bin", type=Path, help="override the built replay binary"
    )
    args = parser.parse_args()
    with held_installation(installed()) as data:
        if data is None:
            raise ValueError("replay data installation missing")
        tools = args.tools.resolve() if args.tools else build()
        replay = args.replay_bin.resolve() if args.replay_bin else tools / "replay"
        if args.replay_case is not None:
            result = replay_case(args.replay_case.resolve(), data, replay)
            print(
                result.status,
                result.field or "",
                result.cut if result.cut is not None else "",
            )
            if result.status == "match":
                return 0
            return 1 if result.status == "difference" else 2

        plan = read_plan(args.plan)
        if plan.case != "camera/unchanged-centre-follow":
            raise ValueError("the reducer requires a camera variation plan")
        recipe, adapter, origin = case_for(plan.case)
        stock, edited = adapter.inputs(args.source.resolve())
        holds = tuple(
            variant.duration
            for variant in variants(
                plan,
                stock,
                edited,
                origin=origin,
                editable=recipe.edit.edit_samples,
                operation=recipe.edit.operation,
            )
        )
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
            return Trial(
                duration,
                window,
                outcome,
                result.folder,
                {row["cut"]: row["changes"] for row in result.original},
                result.reason,
            )

        reduced = shrink(run, args.duration, Window(args.first, args.last), holds)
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
        raise SystemExit(str(error)) from error
