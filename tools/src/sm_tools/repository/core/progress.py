from functools import reduce
from itertools import pairwise
from typing import final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedSequence, ReadableSequence

lazy from .data import (
    Admitted,
    FrameSpan,
    Milestone,
    PlayedRun,
    RunOutcome,
    Stretch,
)


@final
@record
class StretchProgress:
    stretch: Stretch
    from_power_on: int
    passing: int


@final
@record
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
@record
class Stop:
    frame: int
    status: str
    reason: str | None
    issue: int | None


@final
@record
class Progress:
    name: str
    movie: str
    total: int
    consecutive_frames: int
    passing: int
    stretches: FrozenList[StretchProgress]
    runs: FrozenList[RunProgress]
    held: FrozenList[FrameSpan] = FrozenList()
    stop: Stop | None = None

    @property
    def from_power_on(self) -> int:
        return min(self.total, self.consecutive_frames)


def _run_progress(run: PlayedRun) -> RunProgress:
    seed = run.seed_frame
    observed = run.outcome.details.cut
    cut = observed if observed is not None else run.end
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


def _merged(
    spans: ReadableSequence[FrameSpan], span: FrameSpan
) -> FrozenList[FrameSpan]:
    first, last = span
    if spans:
        ((start, end),) = spans[-1:]
        if first <= end + 1:
            return FrozenList((*spans[:-1], (start, max(end, last))))
    return FrozenList((*spans, span))


def _union(runs: ReadableSequence[RunProgress]) -> FrozenList[FrameSpan]:
    return reduce(
        _merged,
        sorted(run.frames for run in runs if run.frames is not None),
        FrozenList[FrameSpan](),
    )


def count(spans: ReadableSequence[FrameSpan], *, first: int, last: int) -> int:
    return sum(
        max(0, min(end, last) - max(start, first) + 1) for start, end in spans
    )


def _stretch_progress(
    stretch: Stretch,
    *,
    from_power_on: int,
    passing: ReadableSequence[FrameSpan],
) -> StretchProgress:
    first, last = stretch.frames
    return StretchProgress(
        stretch=stretch,
        from_power_on=max(0, min(last, from_power_on) - first + 1),
        passing=count(passing, first=first, last=last),
    )


def _held(run: PlayedRun) -> int:
    return run.held


def _stop(
    runs: ReadableSequence[PlayedRun], *, stretches: ReadableSequence[Stretch]
) -> Stop | None:
    furthest = max(
        (run for run in runs if run.power_on),
        key=_held,
        default=None,
    )
    if furthest is None or furthest.outcome.status == "pass":
        return None
    frame = _run_progress(furthest).stop_frame
    outcome = furthest.outcome
    return Stop(
        frame=frame,
        status=outcome.status,
        reason=outcome.details.dependency or outcome.details.field,
        issue=next(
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
    *,
    total: int,
    stretches: ReadableSequence[Stretch],
    runs: ReadableSequence[PlayedRun],
) -> Progress:
    consecutive = max((run.held for run in runs if run.power_on), default=0)
    run_progress = FrozenList(_run_progress(run) for run in runs)
    passing = _union(run_progress)
    return Progress(
        name=milestone.name,
        movie=milestone.movie,
        total=total,
        consecutive_frames=consecutive,
        passing=count(passing, first=1, last=total),
        stretches=FrozenList(
            _stretch_progress(
                stretch, from_power_on=consecutive, passing=passing
            )
            for stretch in stretches
        ),
        runs=run_progress,
        held=passing,
        stop=_stop(runs, stretches=stretches),
    )


def following_frame(before: Stretch | None) -> int:
    if before is None:
        return 1
    _, last = before.frames
    return last + 1


def stretch_out_of_line(stretch: Stretch, *, following: int) -> str | None:
    first, last = stretch.frames
    if first != following or last < first:
        return (
            f"{stretch.name} has frames {first} to {last}, not from "
            f"{following}, the frame after the stretch before"
        )
    return None


def stretch_gap(
    stretches: ReadableSequence[Stretch], *, total: int
) -> str | None:
    out_of_line = next(
        (
            why
            for before, stretch in pairwise((None, *stretches))
            if stretch is not None
            and (
                why := stretch_out_of_line(
                    stretch, following=following_frame(before)
                )
            )
            is not None
        ),
        None,
    )
    if out_of_line is not None:
        return out_of_line
    following = following_frame(next(reversed(stretches), None))
    if following != total + 1:
        return f"the stretches end at frame {following - 1}, not the milestone's {total}"
    return None


@final
@record
class Owned:
    issue: int
    borrowed: FrozenList[str]
    seed_held: FrozenList[str]
    masked: FrozenList[str] = FrozenList()


@final
@record
class Tagged:
    tag: str
    masked: FrozenList[str]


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
    admitted: ReadableSequence[Admitted], *, issue: int, kind: str
) -> Iterator[str]:
    return (
        entry.item
        for entry in admitted
        if entry.kind == kind and issue in entry.issues
    )


def owned(admitted: ReadableSequence[Admitted]) -> OrderedSequence[Owned]:
    issues = sorted(
        FrozenOrderedSet(issue for entry in admitted for issue in entry.issues)
    )
    return FrozenList(
        Owned(
            issue=issue,
            borrowed=FrozenList(_items(admitted, issue=issue, kind="borrowed")),
            seed_held=FrozenList(
                _items(admitted, issue=issue, kind="seed-held")
            ),
            masked=FrozenList(_items(admitted, issue=issue, kind="masked")),
        )
        for issue in issues
    )


def by_tag(admitted: ReadableSequence[Admitted]) -> OrderedSequence[Tagged]:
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
            tag=tag,
            masked=FrozenList(
                entry.item
                for entry in admitted
                if entry.kind == "masked" and tag in entry.tags
            ),
        )
        for tag in tags
    )
