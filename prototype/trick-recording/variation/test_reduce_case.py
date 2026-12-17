from pathlib import Path

import msgspec
import pytest
from reduce_case import Outcome, Trial, Window, selected_failure, shrink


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


def test_sweep_reduction_reproduces_the_selected_inputs_and_difference(tmp_path):
    receipt = tmp_path / "results.toml"
    receipt.write_text(
        'case = "camera/follow"\nfirst_cut = 1232\nlast_cut = 1233\n'
        '[[variant]]\nduration = 3\ninput_sha256 = "candidate"\n'
        'status = "difference"\nfield = "camera.view.y.fraction"\ncut = 1233\n'
    )
    selected, window = selected_failure(receipt, "candidate", "camera/follow")
    assert window == Window(1232, 1233)
    mismatch = Outcome("difference", "camera.view.y.fraction", 1233)

    def run(duration: int, cuts: Window) -> Trial:
        return Trial(
            duration,
            cuts,
            mismatch if duration else Outcome("match"),
            tmp_path,
            {1233: {"camera.view.y.fraction": "event"} if duration else {}},
            input_sha256="candidate" if duration else "control",
        )

    assert shrink(run, 3, window, (0, 3), from_sweep=selected).failure.window == Window(
        1233, 1233
    )
    with pytest.raises(ValueError):
        shrink(
            run,
            3,
            window,
            (0, 3),
            from_sweep=msgspec.structs.replace(selected, input_sha256="wrong"),
        )
