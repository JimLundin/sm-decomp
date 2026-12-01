from typing import TypedDict
lazy from collections.abc import Sequence

from .data import Stretch
lazy from .data import FrameSpan, Milestone, PlayedRun


class StretchProgress(Stretch):
    from_power_on: int
    passing: int


class RunProgress(TypedDict):
    row: str
    start: int
    end: int
    seed_frame: int
    power_on: bool
    frames: FrameSpan | None
    stop_frame: int


class Progress(TypedDict):
    name: str
    movie: str
    total: int
    from_power_on: int
    passing: int
    stretches: Sequence[StretchProgress]
    runs: Sequence[RunProgress]


def _run_progress(run: PlayedRun) -> RunProgress:
    seed = run["seed_frame"]
    outcome = run["outcome"]
    cut = outcome.get("cut", run["end"])
    return {
        "row": run["row"],
        "start": run["start"],
        "end": run["end"],
        "seed_frame": seed,
        "power_on": run["power_on"],
        "frames": (seed + 1, seed + run["held"]) if run["held"] else None,
        "stop_frame": seed - run["start"] + cut,
    }


def _union(runs: Sequence[RunProgress]) -> list[FrameSpan]:
    merged: list[FrameSpan] = []
    for first, last in sorted(
        run["frames"] for run in runs if run["frames"] is not None
    ):
        if merged and first <= merged[-1][1] + 1:
            merged[-1] = (merged[-1][0], max(merged[-1][1], last))
        else:
            merged.append((first, last))
    return merged


def _count(spans: Sequence[FrameSpan], first: int, last: int) -> int:
    return sum(
        max(0, min(end, last) - max(start, first) + 1) for start, end in spans
    )


def measure(
    milestone: Milestone,
    total: int,
    stretches: Sequence[Stretch],
    runs: Sequence[PlayedRun],
) -> Progress:
    from_power_on = min(
        total, max((run["held"] for run in runs if run["power_on"]), default=0)
    )
    run_progress = [_run_progress(run) for run in runs]
    passing = _union(run_progress)
    parts: list[StretchProgress] = []
    for stretch in stretches:
        first, last = stretch["frames"]
        parts.append({
            **stretch,
            "from_power_on": max(0, min(last, from_power_on) - first + 1),
            "passing": _count(passing, first, last),
        })
    return {
        "name": milestone["name"],
        "movie": milestone["movie"],
        "total": total,
        "from_power_on": from_power_on,
        "passing": _count(passing, 1, total),
        "stretches": tuple(parts),
        "runs": tuple(run_progress),
    }
