from pathlib import Path
lazy from collections.abc import Sequence

import pytest

from sm_tools.ci.core.codebase import (
    MOVIE_CELLS,
    bar,
    cell_frames,
    frontier_markdown,
    headline,
    percent,
    progress_markdown,
    stretch_table,
)
from sm_tools.repository.data import (
    Admitted,
    Milestone,
    PlayedRun,
    RunOutcome,
    Stretch,
)
from sm_tools.repository.progress import measure, stretch_gap
from sm_tools.repository.shell.progress import read_admitted, read_progress
lazy from sm_tools.repository.data import FrameSpan

ROOT = Path(__file__).resolve().parent.parent.parent.parent


def held(*runs: tuple[int, int]) -> list[FrameSpan]:
    return [(seed + 1, seed + frames) for seed, frames in runs if frames]


def test_the_movies_cells_draw_each_frame_once_in_order() -> None:
    for total in (15_196, MOVIE_CELLS, 1_000, 7):
        following = 1
        for cell in range(MOVIE_CELLS):
            first, last = cell_frames(cell, total)
            assert first == following, (total, cell)
            following = last + 1
        assert following == total + 1
    assert cell_frames(0, 15_196) == (1, 379)
    assert cell_frames(39, 15_196) == (14_817, 15_196)


@pytest.mark.parametrize(
    ("frames", "total", "shown"),
    [
        (607, 15_196, "3.9%"),
        (5_252, 15_196, "34.5%"),
        (0, 15_196, "0.0%"),
        (15_196, 15_196, "100.0%"),
        (15_195, 15_196, "99.9%"),
        (1, 15_196, "0.1%"),
        (0, 0, "0.0%"),
    ],
)
def test_percentages_round_down_to_a_tenth(
    frames: int, total: int, shown: str
) -> None:
    assert percent(frames, total) == shown


def test_a_bar_fills_its_share_of_the_total() -> None:
    assert bar(0, 15_196, 40) == "░" * 40
    assert bar(2_136, 15_196, 40).startswith("█████░")
    assert bar(1, 15_196, 40).count("█") == 1
    assert bar(15_195, 15_196, 40).count("█") == 39
    assert bar(15_196, 15_196, 40) == "█" * 40
    assert bar(0, 0, 40) == "░" * 40


def test_the_headline_draws_each_cell_as_most_of_its_frames() -> None:
    drawn = headline(held((0, 25), (50, 14), (100, 4)), 400, 25)
    assert drawn == "██░░░▓" + "░" * (MOVIE_CELLS - 6)
    assert headline(held((0, 6), (5, 10)), 400, 6).startswith("█")
    assert headline(held((0, 4), (4, 10)), 400, 4).startswith("▓")
    assert headline(held((0, 5), (5, 5)), 400, 5).startswith("▓")
    assert headline([], 400, 0) == "░" * 40


def test_the_headline_fills_only_when_the_movie_is_whole() -> None:
    most = [(cell * 10, 6) for cell in range(40)]
    assert headline(held(*most), 400, 0) == "░" + "▓" * 39
    fewer = [(cell * 10, 5 if cell == 3 else 6) for cell in range(40)]
    assert headline(held(*fewer), 400, 0) == "▓▓▓░" + "▓" * 36
    assert headline(held((0, 400)), 400, 400) == "█" * 40


def three() -> list[Stretch]:
    return [
        Stretch("Boot", (1, 100), 1),
        Stretch("Title", (101, 300), 2),
        Stretch("Ceres", (301, 400), 3),
    ]


def from_power_on(frames: int) -> PlayedRun:
    return PlayedRun(
        "any-power-on", 0, 10, frames, RunOutcome("pass"), 0, power_on=True
    )


def table(runs: Sequence[PlayedRun]) -> str:
    return stretch_table(
        measure(Milestone("M", "any", "any:1"), 400, three(), runs)
    )


def test_only_continuous_power_on_completion_earns_a_tick() -> None:
    seeded = PlayedRun(
        "later", 0, 10, 400, RunOutcome("pass"), 0, power_on=False
    )
    partial = table([from_power_on(150), seeded])
    boot = next(row for row in partial.splitlines() if row.startswith("| Boot"))
    assert boot.endswith(
        "`&nbsp;✓ | [#1](https://github.com/JimLundin/sm-decomp/issues/1) |"
    )
    assert "| **Title** |" in partial
    assert partial.count("&nbsp;✓") == 1
    none = table([seeded])
    assert "| **Boot** |" in none
    assert "&nbsp;✓" not in none
    whole = table([from_power_on(400)])
    assert "**" not in whole
    assert whole.count("&nbsp;✓") == 3


def test_a_stretch_is_drawn_where_it_lies_in_the_movie() -> None:
    rows = table([]).splitlines()
    places = [
        place.strip().strip("`")
        for _, _, place, *_ in (
            row.split("|") for row in rows if "/issues/" in row
        )
    ]
    assert places == [
        "━" * 10 + "·" * 30,
        "·" * 10 + "━" * 20 + "·" * 10,
        "·" * 30 + "━" * 10,
    ]


@pytest.mark.parametrize(
    ("stretches", "total", "why"),
    [
        (three(), 401, "end at frame 400, not the milestone's 401"),
        (three()[1:], 400, "Title has frames 101 to 300, not from 1"),
        ([*three()[:1], *three()[2:]], 400, "not from 101"),
        ([Stretch("Back", (1, 0), 1)], 0, "Back has frames 1 to 0"),
    ],
)
def test_the_stretches_cover_the_milestone_back_to_back(
    stretches: Sequence[Stretch], total: int, why: str
) -> None:
    assert why in (stretch_gap(stretches, total) or "")


def test_the_committed_stretches_render_without_cargo() -> None:
    assert stretch_gap(three(), 400) is None
    page = progress_markdown(read_progress(ROOT))
    assert page.startswith("The milestone is **")
    assert "### By stretch" in page


def frontier(runs: Sequence[PlayedRun], admitted: Sequence[Admitted]) -> str:
    progress = measure(
        Milestone("Through Ceres", "any", "any:1"), 400, three(), runs
    )
    return frontier_markdown(progress, admitted)


def stopped(cut: int) -> PlayedRun:
    outcome = RunOutcome("unsupported", cut, dependency="the next room")
    return PlayedRun("any-power-on", 0, cut, cut - 1, outcome, 0, power_on=True)


LAG = Admitted("borrowed", "lag", issues=[1049])
SOUND = Admitted("borrowed", "sound replies", issues=[1049, 1050])
MASKED = Admitted("masked", "a field", tags=["E1"])


def test_the_headline_shows_both_figures_and_each_borrowed_input() -> None:
    page = frontier([stopped(401), from_power_on(150)], [LAG, SOUND, MASKED])
    assert page.startswith("### Through Ceres\n\n")
    assert "- **400 of 400** cuts held from power-on\n" in page
    assert (
        "- **0 of 400** cuts held from power-on with nothing borrowed" in page
    )
    assert (
        "It stops at frame 401 (unsupported: the next room), past the" in page
    )
    issues = "https://github.com/JimLundin/sm-decomp/issues"
    assert f"- lag ([#1049]({issues}/1049))\n" in page
    assert (
        f"- sound replies ([#1049]({issues}/1049), [#1050]({issues}/1050))\n"
        in page
    )
    assert "a field" not in page


def test_a_run_that_borrows_nothing_shows_the_figures_equal() -> None:
    page = frontier([stopped(151)], [MASKED])
    assert "- **150 of 400** cuts held from power-on\n" in page
    assert "- **150 of 400** cuts held from power-on with nothing" in page
    assert (
        "It stops at frame 151 (unsupported: the next room), work in [#2]"
        in page
    )
    assert page.endswith("The run borrows nothing from the records.\n")


def test_the_headline_without_a_stop() -> None:
    assert "No run plays from power-on yet." in frontier([], [])
    whole = frontier([from_power_on(400)], [])
    assert "holds every cut it was asked for" in whole


def test_the_committed_headline_names_the_milestone_and_its_borrowing() -> None:
    progress = read_progress(ROOT)
    admitted = read_admitted(ROOT)
    page = frontier_markdown(progress, admitted)
    assert page.startswith(f"### {progress.name}\n")
    held = progress.from_power_on
    assert (
        f"**{held:,} of {progress.total:,}** cuts held from power-on\n" in page
    )
    borrowed = [entry for entry in admitted if entry.kind == "borrowed"]
    alone = 0 if borrowed else held
    assert f"**{alone:,} of {progress.total:,}** cuts held" in page
    assert page.count("\n- ") == 2 + len(borrowed)
