from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.codebase import (
    changes,
    commit_rows,
    frontier_rows,
    stretch_rows,
)
from sm_tools.core.repository.data import Stretch


def row(**fields: str | int | bool) -> FrozenOrderedDict[str, str | int | bool]:
    return FrozenOrderedDict.of(fields)


def test_each_stretch_holds_the_frames_up_to_the_reach() -> None:
    stretches = FrozenList((
        Stretch(name="Boot", frames=(1, 100), issue=1),
        Stretch(name="Title", frames=(101, 300), issue=2),
        Stretch(name="Ceres", frames=(301, 400), issue=3),
    ))
    assert stretch_rows(stretches, reach=101) == (
        row(name="Boot", first=1, last=100, held=100, issue=1),
        row(name="Title", first=101, last=300, held=1, issue=2),
        row(name="Ceres", first=301, last=400, held=0, issue=3),
    )
    held = FrozenList(
        row.get("held")
        for reach in (300, 0)
        for row in stretch_rows(stretches, reach=reach)
    )
    assert held == (100, 200, 0, 0, 0, 0)


def test_changes_count_the_commits_that_name_each_file() -> None:
    log = "b.rs\na.rs\n\nb.rs\n\n\nb.rs\n"
    assert changes(log) == FrozenOrderedDict.of({"a.rs": 1, "b.rs": 3})
    assert not changes("")


def test_the_frontier_keeps_the_last_frame_reached_each_day() -> None:
    reached = FrozenList((
        ("2026-11-24", 270),
        ("2026-11-25", 300),
        ("2026-11-25", 2219),
        ("2026-11-27", 2219),
    ))
    assert frontier_rows(reached) == (
        row(date="2026-11-24", frame=270),
        row(date="2026-11-25", frame=2219),
        row(date="2026-11-27", frame=2219),
    )
    assert not frontier_rows(FrozenList())


def test_commits_are_counted_by_day_in_date_order() -> None:
    log = "2026-12-02\n2026-12-01\n2026-12-02\n"
    assert commit_rows(log) == (
        row(date="2026-12-01", commits=1),
        row(date="2026-12-02", commits=2),
    )
    assert not commit_rows("")
