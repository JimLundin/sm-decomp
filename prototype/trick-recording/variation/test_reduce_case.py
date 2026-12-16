from pathlib import Path

import pytest
from reduce_case import Outcome, SweepVariant, Trial, Window, shrink


def test_shortens_window_and_ignores_a_different_earlier_failure():
    expected = Outcome("difference", "camera.view.y.fraction", 1233)
    control = Outcome("match")
    failed = Outcome("difference", "camera.view.x.pixel", 1233)

    def run(duration: int, window: Window) -> Trial:
        outcome = {0: control, 1: failed, 2: expected, 3: expected}[duration]
        return Trial(duration, window, outcome, Path("unused"))

    reduced = shrink(run, 3, Window(1231, 1234))

    assert reduced.failure.duration == 2
    assert reduced.failure.window == Window(1233, 1233)
    assert reduced.failure.outcome == expected
    assert [trial.duration for trial in reduced.probes] == [3, 0, 3, 0, 1, 2]


def test_control_must_match_before_edit_can_explain_the_difference():
    mismatch = Outcome("difference", "camera.view.y.fraction", 1233)

    def run(duration: int, window: Window) -> Trial:
        return Trial(duration, window, mismatch, Path("unused"))

    with pytest.raises(ValueError):
        shrink(run, 3, Window(1233, 1233))


def test_selected_sweep_mismatch_must_reproduce_before_reduction():
    mismatch = Outcome("difference", "camera.view.y.fraction", 1233)
    receipt = SweepVariant(
        3, "expected-input", "difference", mismatch.field, mismatch.cut
    )

    def run(duration: int, window: Window) -> Trial:
        return Trial(duration, window, mismatch, Path("unused"), "different-input")

    with pytest.raises(ValueError):
        shrink(run, 3, Window(1233, 1233), from_sweep=receipt)
