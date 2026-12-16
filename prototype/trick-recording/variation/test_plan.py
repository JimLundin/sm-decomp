from hashlib import sha256

import pytest
from plan import Plan, effective_pads, variants


def test_only_edited_prefix_changes_and_duplicate_streams_run_once():
    stock = b"0100\n0101\n0100\n0000\n"
    edited = b"0100\n0201\n0200\n0000\n"
    plan = Plan("movement/soft-touchdown-57", 24, 24, 26, (0, 1, 2), 3)
    rows = list(variants(plan, stock, edited, origin=24, editable=(24, 27)))
    expected = b"0100\n0201\n0100\n0000\n"
    assert [(row.duration, row.id) for row in rows] == [
        (0, sha256(stock).hexdigest()),
        (2, sha256(expected).hexdigest()),
    ]


@pytest.mark.parametrize("duration", [-1, 4, 5])
def test_overlay_cannot_consume_preview(duration):
    stream = b"0100\n" * 4
    with pytest.raises(ValueError):
        effective_pads(stream, stream, 0, duration)


@pytest.mark.parametrize(
    "durations,budget", [((1,), 1), ((0, 1), 1), ((0, 4), 2), ((0, -1), 2)]
)
def test_invalid_plan_cannot_silently_drop_a_trial(durations, budget):
    plan = Plan("example", 24, 24, 27, durations, budget)
    with pytest.raises(ValueError):
        list(variants(plan, b"a\n" * 5, b"b\n" * 5, origin=24, editable=(24, 27)))


def test_other_buttons_cannot_change_even_with_a_horizontal_edit():
    plan = Plan("example", 0, 0, 0, (0, 1), 2)
    with pytest.raises(ValueError):
        list(
            variants(plan, b"0100\n0000\n", b"0201\n0000\n", origin=0, editable=(0, 1))
        )
