from itertools import pairwise
from typing import final

from std.collections import FrozenList
from std.record import record
lazy from std.collections import OrderedSequence

lazy from .data import (
    Admitted,
    Milestone,
    PlayedRun,
    Stretch,
)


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
    stretches: FrozenList[Stretch]
    selected: PlayedRun | None
    stop: Stop | None

    @property
    def consecutive_frames(self) -> int | None:
        return self.selected.held if self.selected is not None else None


def _held(run: PlayedRun) -> int:
    return run.held


def _stop(
    run: PlayedRun | None,
    *,
    stretches: OrderedSequence[Stretch],
) -> Stop | None:
    if run is None or run.outcome.status == "pass":
        return None
    outcome = run.outcome
    observed = outcome.cut
    cut = observed if observed is not None else run.end
    frame = run.seed_frame - run.start + cut
    return Stop(
        frame=frame,
        status=outcome.status,
        reason=outcome.dependency or outcome.field,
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
    stretches: OrderedSequence[Stretch],
    runs: OrderedSequence[PlayedRun],
) -> Progress:
    furthest = max(
        (run for run in runs if run.origin == "power-on"),
        key=_held,
        default=None,
    )
    return Progress(
        name=milestone.name,
        movie=milestone.movie,
        total=total,
        stretches=FrozenList.of(stretches),
        selected=furthest,
        stop=_stop(furthest, stretches=stretches),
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
    stretches: OrderedSequence[Stretch],
    *,
    total: int,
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
    latest = next(reversed(stretches), None)
    following = following_frame(latest)
    if following != total + 1:
        return f"the stretches end at frame {following - 1}, not the milestone's {total}"
    return None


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
