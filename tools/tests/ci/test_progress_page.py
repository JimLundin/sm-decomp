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
    run_span,
    stretch_table,
    timeline_markdown,
)
from sm_tools.repository.core.data import (
    Admitted,
    Milestone,
    PlayedRun,
    RunOutcome,
    Stretch,
)
from sm_tools.repository.core.progress import measure, stretch_gap
from sm_tools.repository.shell.progress import read_admitted, read_progress
from sm_tools.shell.checkout import ROOT
lazy from sm_tools.repository.core.data import FrameSpan


def held(*runs: tuple[int, int]) -> list[FrameSpan]:
    return [(seed + 1, seed + frames) for seed, frames in runs if frames]


def test_the_movies_cells_draw_each_frame_once_in_order() -> None:
    for total in (15_196, MOVIE_CELLS, 1_000, 7):
        following = 1
        for cell in range(MOVIE_CELLS):
            first, last = cell_frames(cell, total=total)
            assert first == following, (total, cell)
            following = last + 1
        assert following == total + 1
    assert cell_frames(0, total=15_196) == (1, 379)
    assert cell_frames(39, total=15_196) == (14_817, 15_196)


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
    assert percent(frames, total=total) == shown


def test_a_bar_fills_its_share_of_the_total() -> None:
    assert bar(0, total=15_196, cells=40) == "░" * 40
    assert bar(2_136, total=15_196, cells=40).startswith("█████░")
    assert bar(1, total=15_196, cells=40).count("█") == 1
    assert bar(15_195, total=15_196, cells=40).count("█") == 39
    assert bar(15_196, total=15_196, cells=40) == "█" * 40
    assert bar(0, total=0, cells=40) == "░" * 40


def test_the_headline_draws_each_cell_as_most_of_its_frames() -> None:
    drawn = headline(
        held((0, 25), (50, 14), (100, 4)), total=400, from_power_on=25
    )
    assert drawn == "██░░░▓" + "░" * (MOVIE_CELLS - 6)
    assert headline(
        held((0, 6), (5, 10)), total=400, from_power_on=6
    ).startswith("█")
    assert headline(
        held((0, 4), (4, 10)), total=400, from_power_on=4
    ).startswith("▓")
    assert headline(
        held((0, 5), (5, 5)), total=400, from_power_on=5
    ).startswith("▓")
    assert headline([], total=400, from_power_on=0) == "░" * 40


def test_the_headline_fills_only_when_the_movie_is_whole() -> None:
    most = [(cell * 10, 6) for cell in range(40)]
    assert headline(held(*most), total=400, from_power_on=0) == "░" + "▓" * 39
    fewer = [(cell * 10, 5 if cell == 3 else 6) for cell in range(40)]
    assert (
        headline(held(*fewer), total=400, from_power_on=0) == "▓▓▓░" + "▓" * 36
    )
    assert headline(held((0, 400)), total=400, from_power_on=400) == "█" * 40


def three() -> list[Stretch]:
    return [
        Stretch(name="Boot", frames=(1, 100), issue=1),
        Stretch(name="Title", frames=(101, 300), issue=2),
        Stretch(name="Ceres", frames=(301, 400), issue=3),
    ]


def from_power_on(frames: int) -> PlayedRun:
    return PlayedRun(
        row="any-power-on",
        start=0,
        end=10,
        held=frames,
        outcome=RunOutcome("pass"),
        seed_frame=0,
        power_on=True,
    )


def table(runs: Sequence[PlayedRun], admitted: Sequence[Admitted] = ()) -> str:
    return stretch_table(
        measure(
            Milestone(name="M", movie="any", ends="any:1"),
            total=400,
            stretches=three(),
            runs=runs,
        ),
        admitted=admitted,
    )


def test_only_continuous_power_on_completion_earns_a_tick() -> None:
    seeded = PlayedRun(
        row="later",
        start=0,
        end=10,
        held=400,
        outcome=RunOutcome("pass"),
        seed_frame=0,
        power_on=False,
    )
    partial = table([from_power_on(150), seeded])
    boot = next(row for row in partial.splitlines() if row.startswith("| Boot"))
    assert "`&nbsp;✓<br>100 / 100 (100.0%) |" in boot
    assert boot.endswith(
        "| [#1](https://github.com/JimLundin/sm-decomp/issues/1) |"
    )
    assert "| **Title**<br>101 to 300 |" in partial
    assert partial.count("&nbsp;✓") == 1
    none = table([seeded])
    assert "| **Boot**<br>1 to 100 |" in none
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


def _counted(cells: Sequence[str]) -> list[str]:
    match [cell.strip() for cell in cells]:
        case [_, _, _, power_on, *held, _, _]:
            _, _, frames = power_on.rpartition("<br>")
            return [frames, *held]
        case _:
            return []


def counts(
    runs: Sequence[PlayedRun], admitted: Sequence[Admitted] = ()
) -> list[list[str]]:
    return [
        _counted(row.split("|"))
        for row in table(runs, admitted).splitlines()
        if "/issues/" in row
    ]


def test_each_stretch_counts_overlapping_runs_once_from_any_seed() -> None:
    runs = [
        from_power_on(50),
        PlayedRun(
            row="a",
            start=0,
            end=10,
            held=100,
            outcome=RunOutcome("pass"),
            seed_frame=120,
            power_on=False,
        ),
        PlayedRun(
            row="b",
            start=0,
            end=10,
            held=120,
            outcome=RunOutcome("pass"),
            seed_frame=200,
            power_on=False,
        ),
    ]
    assert counts(runs) == [
        [*["50 / 100 (50.0%)"] * 3, "0 / 100 (0.0%)"],
        ["0 / 200 (0.0%)", *["180 / 200 (90.0%)"] * 2, "0 / 200 (0.0%)"],
        ["0 / 100 (0.0%)", *["20 / 100 (20.0%)"] * 2, "0 / 100 (0.0%)"],
    ]


def test_a_stretch_held_with_borrowed_inputs_is_counted_apart() -> None:
    runs = [from_power_on(150)]
    none = "0 / 200 (0.0%)"
    half = "50 / 200 (25.0%)"
    _, title, _ = counts(runs)
    assert title == [half, half, half, none]
    _, title, _ = counts(runs, [LAG, MASKED])
    assert title == [half, half, none, half]
    _, title, _ = counts(runs, [MASKED])
    assert title == [half, half, half, none]


@pytest.mark.parametrize(
    ("stretches", "total", "why"),
    [
        (three(), 401, "end at frame 400, not the milestone's 401"),
        (three()[1:], 400, "Title has frames 101 to 300, not from 1"),
        ([*three()[:1], *three()[2:]], 400, "not from 101"),
        (
            [Stretch(name="Back", frames=(1, 0), issue=1)],
            0,
            "Back has frames 1 to 0",
        ),
    ],
)
def test_the_stretches_cover_the_milestone_back_to_back(
    stretches: Sequence[Stretch], total: int, why: str
) -> None:
    assert why in (stretch_gap(stretches, total=total) or "")


def test_the_committed_stretches_render_without_cargo() -> None:
    assert stretch_gap(three(), total=400) is None
    progress = read_progress(ROOT)
    assert progress_markdown(progress).startswith("The milestone is **")
    table = stretch_table(progress, admitted=read_admitted(ROOT))
    assert table.startswith("### By stretch\n")
    assert table.count("/issues/") == len(progress.stretches)


def frontier(runs: Sequence[PlayedRun], admitted: Sequence[Admitted]) -> str:
    progress = measure(
        Milestone(name="Through Ceres", movie="any", ends="any:1"),
        total=400,
        stretches=three(),
        runs=runs,
    )
    return frontier_markdown(progress, admitted=admitted)


def stopped(cut: int) -> PlayedRun:
    outcome = RunOutcome("unsupported", cut, dependency="the next room")
    return PlayedRun(
        row="any-power-on",
        start=0,
        end=cut,
        held=cut - 1,
        outcome=outcome,
        seed_frame=0,
        power_on=True,
    )


LAG = Admitted(kind="borrowed", item="lag", issues=[1049])
SOUND = Admitted(kind="borrowed", item="sound replies", issues=[1049, 1050])
MASKED = Admitted(kind="masked", item="a field", tags=["E1"])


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
    page = frontier_markdown(progress, admitted=admitted)
    assert page.startswith(f"### {progress.name}\n")
    held = progress.from_power_on
    assert (
        f"**{held:,} of {progress.total:,}** cuts held from power-on\n" in page
    )
    borrowed = [entry for entry in admitted if entry.kind == "borrowed"]
    alone = 0 if borrowed else held
    assert f"**{alone:,} of {progress.total:,}** cuts held" in page
    assert page.count("\n- ") == 2 + len(borrowed)


def timeline(
    runs: Sequence[PlayedRun], admitted: Sequence[Admitted] = ()
) -> str:
    progress = measure(
        Milestone(name="M", movie="any", ends="any:1"),
        total=400,
        stretches=three(),
        runs=runs,
    )
    return timeline_markdown(progress, admitted=admitted)


def seeded(seed: int, frames: int) -> PlayedRun:
    return PlayedRun(
        row="chain",
        start=0,
        end=frames,
        held=frames,
        outcome=RunOutcome("pass"),
        seed_frame=seed,
        power_on=False,
    )


def spans(page: str) -> list[str]:
    return [
        span
        for _, span, *_ in (
            row.split("`") for row in page.splitlines() if "/issues/" in row
        )
    ]


def test_each_run_is_a_span_from_its_seed_with_its_stop_marked() -> None:
    page = timeline([seeded(300, 50), stopped(151)])
    assert spans(page) == [
        "█" * 15 + "┃" + "·" * 24,
        "·" * 30 + "█" * 5 + "·" * 5,
    ]
    assert "| 1 to 150 | frame 151 (unsupported: the next room) |" in page
    assert "| 301 to 350 | holds through cut 50 |" in page


def test_the_stretches_are_bands_on_the_runs_cells() -> None:
    band = next(row for row in timeline([]).splitlines() if "Stretches" in row)
    assert f"`{'▀' * 10}{'▄' * 20}{'▀' * 10}`" in band


def test_a_span_held_with_borrowed_inputs_is_drawn_apart_and_lists_them() -> (
    None
):
    quoted = Admitted(kind="borrowed", item='the "next" cut', issues=[1049])
    page = timeline([seeded(300, 50)], [LAG, quoted, MASKED])
    assert spans(page) == ["·" * 30 + "▒" * 5 + "·" * 5]
    issues = "https://github.com/JimLundin/sm-decomp/issues"
    hover = (
        "chain from the seed at frame 300: frames 301 to 350, holds every "
        'cut through 50; borrows: lag; the \\"next\\" cut'
    )
    assert f'| [chain]({issues}/3 "{hover}") |' in page
    alone = timeline([seeded(300, 50)], [MASKED])
    assert "borrows nothing from the records" in alone
    assert all("▒" not in span for span in spans(alone))


def test_a_run_without_held_frames_shows_only_its_stop() -> None:
    progress = measure(
        Milestone(name="M", movie="any", ends="any:1"),
        total=400,
        stretches=three(),
        runs=[stopped(1)],
    )
    (run,) = progress.runs
    assert run_span(run, total=400, borrowing=False) == "┃" + "·" * 39


def test_the_committed_timeline_draws_every_run() -> None:
    progress = read_progress(ROOT)
    page = timeline_markdown(progress, admitted=read_admitted(ROOT))
    first, *rest = spans(page)
    assert len(rest) == len(progress.runs) - 1
    assert first.startswith(("█", "▒"))
