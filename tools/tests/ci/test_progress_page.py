from typing import TypedDict

import pytest
from std.collections import FrozenList
from std.decode import decoded_json
from std.result import Ok
from std.schema import JsonValue
lazy from std.collections import ReadableSequence

from sm_tools.ci.core.codebase import percent
from sm_tools.ci.shell.codebase import snapshot
from sm_tools.repository.core.data import Stretch
from sm_tools.repository.core.progress import stretch_gap
from sm_tools.repository.shell.progress import (
    read_admitted,
    read_movie,
    read_progress,
)
from sm_tools.shell.checkout import ROOT


@pytest.mark.parametrize(
    ("frames", "total", "shown"),
    FrozenList((
        (607, 15_196, "3.9%"),
        (5_252, 15_196, "34.5%"),
        (0, 15_196, "0.0%"),
        (15_196, 15_196, "100.0%"),
        (15_195, 15_196, "99.9%"),
        (1, 15_196, "0.1%"),
        (0, 0, "0.0%"),
    )),
)
def test_percentages_round_down_to_a_tenth(
    frames: int, total: int, shown: str
) -> None:
    assert percent(frames, total=total) == shown


def three() -> FrozenList[Stretch]:
    return FrozenList((
        Stretch(name="Boot", frames=(1, 100), issue=1),
        Stretch(name="Title", frames=(101, 300), issue=2),
        Stretch(name="Ceres", frames=(301, 400), issue=3),
    ))


@pytest.mark.parametrize(
    ("stretches", "total", "why"),
    FrozenList((
        (three(), 401, "end at frame 400, not the milestone's 401"),
        (three()[1:], 400, "Title has frames 101 to 300, not from 1"),
        (FrozenList((*three()[:1], *three()[2:])), 400, "not from 101"),
        (
            FrozenList((Stretch(name="Back", frames=(1, 0), issue=1),)),
            0,
            "Back has frames 1 to 0",
        ),
    )),
)
def test_the_stretches_cover_the_milestone_back_to_back(
    stretches: ReadableSequence[Stretch], total: int, why: str
) -> None:
    assert why in (stretch_gap(stretches, total=total) or "")


class Measurement(TypedDict, extra_items=JsonValue):
    movieFrames: int
    milestoneFrames: int
    reach: int | None
    alone: int | None


def test_snapshot_measures_reviewed_frames() -> None:
    measured = read_progress(ROOT)
    movie = read_movie(ROOT, measured.movie)
    data = decoded_json(snapshot(ROOT), Measurement)
    assert isinstance(data, Ok)
    assert data.value.get("movieFrames") == movie.get("frames")
    assert data.value.get("milestoneFrames") == measured.total
    assert data.value.get("reach") == measured.consecutive_frames
    borrowed = any(row.kind == "borrowed" for row in read_admitted(ROOT))
    reach = measured.consecutive_frames
    assert reach is not None
    assert data.value.get("alone") == (
        0 if borrowed else min(measured.total, reach)
    )
