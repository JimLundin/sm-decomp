from dataclasses import dataclass
from typing import final
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedSet

lazy from .data import (
    Admitted,
    FrameSpan,
    Milestone,
    PlayedRun,
    RunOutcome,
    Stretch,
)


@final
@dataclass(frozen=True, slots=True)
class StretchProgress:
    stretch: Stretch
    from_power_on: int
    passing: int


@final
@dataclass(frozen=True, slots=True)
class RunProgress:
    row: str
    start: int
    end: int
    seed_frame: int
    power_on: bool
    frames: FrameSpan | None
    stop_frame: int
    outcome: RunOutcome


@final
@dataclass(frozen=True, slots=True)
class Stop:
    frame: int
    status: str
    reason: str | None
    issue: int | None


@final
@dataclass(frozen=True, slots=True)
class Progress:
    name: str
    movie: str
    total: int
    from_power_on: int
    passing: int
    stretches: Sequence[StretchProgress]
    runs: Sequence[RunProgress]
    held: Sequence[FrameSpan] = ()
    stop: Stop | None = None


def _run_progress(run: PlayedRun) -> RunProgress:
    seed = run.seed_frame
    cut = run.outcome.cut if run.outcome.cut is not None else run.end
    return RunProgress(
        row=run.row,
        start=run.start,
        end=run.end,
        seed_frame=seed,
        power_on=run.power_on,
        frames=(seed + 1, seed + run.held) if run.held else None,
        stop_frame=seed - run.start + cut,
        outcome=run.outcome,
    )


def _merged(spans: Sequence[FrameSpan], span: FrameSpan) -> list[FrameSpan]:
    first, last = span
    match spans:
        case [*earlier, (start, end)] if first <= end + 1:
            return [*earlier, (start, max(end, last))]
        case _:
            return [*spans, span]


def _union(runs: Sequence[RunProgress]) -> list[FrameSpan]:
    merged: list[FrameSpan] = []
    for span in sorted(run.frames for run in runs if run.frames is not None):
        merged = _merged(merged, span)
    return merged


def count(spans: Sequence[FrameSpan], first: int, last: int) -> int:
    return sum(
        max(0, min(end, last) - max(start, first) + 1) for start, end in spans
    )


def _stretch_progress(
    stretch: Stretch, from_power_on: int, passing: Sequence[FrameSpan]
) -> StretchProgress:
    first, last = stretch.frames
    return StretchProgress(
        stretch,
        from_power_on=max(0, min(last, from_power_on) - first + 1),
        passing=count(passing, first, last),
    )


def _stop(
    runs: Sequence[PlayedRun], stretches: Sequence[Stretch]
) -> Stop | None:
    furthest = max(
        (run for run in runs if run.power_on),
        key=lambda run: run.held,
        default=None,
    )
    if furthest is None or furthest.outcome.status == "pass":
        return None
    frame = _run_progress(furthest).stop_frame
    outcome = furthest.outcome
    return Stop(
        frame,
        outcome.status,
        outcome.dependency or outcome.field,
        next(
            (
                stretch.issue
                for stretch, (first, last) in (
                    (stretch, stretch.frames) for stretch in stretches
                )
                if first <= frame <= last
            ),
            None,
        ),
    )


def measure(
    milestone: Milestone,
    total: int,
    stretches: Sequence[Stretch],
    runs: Sequence[PlayedRun],
) -> Progress:
    from_power_on = min(
        total, max((run.held for run in runs if run.power_on), default=0)
    )
    run_progress = tuple(_run_progress(run) for run in runs)
    passing = _union(run_progress)
    return Progress(
        name=milestone.name,
        movie=milestone.movie,
        total=total,
        from_power_on=from_power_on,
        passing=count(passing, 1, total),
        stretches=tuple(
            _stretch_progress(stretch, from_power_on, passing)
            for stretch in stretches
        ),
        runs=run_progress,
        held=tuple(passing),
        stop=_stop(runs, stretches),
    )


def stretch_gap(stretches: Sequence[Stretch], total: int) -> str | None:
    following = 1
    for stretch in stretches:
        first, last = stretch.frames
        if first != following or last < first:
            return (
                f"{stretch.name} has frames {first} to {last}, not from "
                f"{following}, the frame after the stretch before"
            )
        following = last + 1
    if following != total + 1:
        return f"the stretches end at frame {following - 1}, not the milestone's {total}"
    return None


@final
@dataclass(frozen=True, slots=True)
class Owned:
    issue: int
    borrowed: Sequence[str]
    seed_held: Sequence[str]
    masked: Sequence[str] = ()


@final
@dataclass(frozen=True, slots=True)
class Tagged:
    tag: str
    masked: Sequence[str]


def unowned(entry: Admitted) -> str | None:
    if entry.kind == "masked":
        return (
            None
            if entry.issues or entry.tags
            else "a masked item names no issues and no domain tag"
        )
    if entry.tags:
        return "only a masked item may name a domain tag"
    return None if entry.issues else "an item names no issues"


def _items(
    admitted: Sequence[Admitted], issue: int, kind: str
) -> FrozenList[str]:
    return FrozenList(
        entry.item
        for entry in admitted
        if entry.kind == kind and issue in entry.issues
    )


def owned(admitted: Sequence[Admitted]) -> FrozenList[Owned]:
    issues = sorted(
        FrozenOrderedSet(issue for entry in admitted for issue in entry.issues)
    )
    return FrozenList(
        Owned(
            issue,
            borrowed=_items(admitted, issue, "borrowed"),
            seed_held=_items(admitted, issue, "seed-held"),
            masked=_items(admitted, issue, "masked"),
        )
        for issue in issues
    )


def by_tag(admitted: Sequence[Admitted]) -> FrozenList[Tagged]:
    tags = sorted(
        FrozenOrderedSet(
            tag
            for entry in admitted
            if entry.kind == "masked"
            for tag in entry.tags
        )
    )
    return FrozenList(
        Tagged(
            tag,
            FrozenList(
                entry.item
                for entry in admitted
                if entry.kind == "masked" and tag in entry.tags
            ),
        )
        for tag in tags
    )
