from pathlib import Path

import pytest
from reduce_case import Outcome, Trial, Window, shrink


def test_shortens_window_and_ignores_a_different_earlier_failure():
    expected = Outcome("difference", "camera.view.y.fraction", 1233)
    control = Outcome("match")
    failed = Outcome("difference", "camera.view.x.pixel", 1233)

    def run(duration: int, window: Window) -> Trial:
        outcome = {0: control, 1: failed, 2: expected, 3: expected}[duration]
        changes = {1233: {expected.field: "event"} if duration else {}}
        return Trial(duration, window, outcome, Path("unused"), changes)

    reduced = shrink(run, 3, Window(1231, 1234), (0, 1, 2, 3))

    assert reduced.failure.duration == 2
    assert reduced.failure.window == Window(1233, 1233)
    assert reduced.failure.outcome == expected
    assert [trial.duration for trial in reduced.probes] == [3, 0, 3, 1, 2]


def test_control_must_have_a_distinct_original_transition():
    mismatch = Outcome("difference", "camera.view.y.fraction", 1233)

    def run(duration: int, window: Window) -> Trial:
        return Trial(
            duration,
            window,
            mismatch,
            Path("unused"),
            {1233: {mismatch.field: "event"}},
        )

    with pytest.raises(ValueError):
        shrink(run, 3, Window(1233, 1233), (0, 3))
