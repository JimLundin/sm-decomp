import os
lazy from pathlib import Path

import pytest
from hypothesis import given
from hypothesis import strategies as st
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.trend import FIGURES_REF as NOTES
from sm_tools.ci.core.trend import (
    GAP,
    LEVELS,
    NO_FIGURES,
    RECORD,
    TREND_COMMITS,
    Figures,
    Point,
    figures_line,
    history,
    noted,
    sparkline,
    trend_markdown,
)
from sm_tools.ci.shell.trend import main_history, measured
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.git import git

FIXTURE_GIT = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "fixture",
    "GIT_AUTHOR_EMAIL": "fixture@invalid",
    "GIT_COMMITTER_NAME": "fixture",
    "GIT_COMMITTER_EMAIL": "fixture@invalid",
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
})
LOW, MIDDLE, HIGH = LEVELS[:1], LEVELS[3:4], LEVELS[-1:]


@pytest.fixture
def three_commits(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, FrozenList[str]]:
    for name, value in FIXTURE_GIT.items():
        monkeypatch.setenv(name, value)
    git(str(tmp_path), "init", "-q", "-b", "main").check_returncode()
    return tmp_path, FrozenList(
        committed(tmp_path, name) for name in ("one", "two", "three")
    )


def committed(repo: Path, name: str) -> str:
    git(
        str(repo), "commit", "-q", "--allow-empty", "-m", name
    ).check_returncode()
    head = git(str(repo), "rev-parse", "HEAD")
    head.check_returncode()
    return head.stdout.strip()


@given(st.integers(0, 10**6), st.integers(0, 10**6), st.integers(0, 10**6))
def test_a_figures_line_reads_back_as_its_figures(
    held: int, alone: int, decisions: int
) -> None:
    figures = Figures(held, alone, decisions)
    assert noted(f"rust lint game\n{figures_line(figures)}\n") == figures


def test_a_note_without_figures_is_unmeasured() -> None:
    assert noted("rust lint game\nfigures held=1\n") is None
    assert noted("") is None


def test_a_planted_note_on_one_of_three_commits_leaves_two_gaps(
    three_commits: tuple[Path, FrozenList[str]],
) -> None:
    repo, (first, second, third) = three_commits
    figures = Figures(5, 3, 40)
    git(
        str(repo), "notes", f"--ref={NOTES}", "add", "-m", "rust lint a", first
    ).check_returncode()
    git(
        str(repo),
        "notes",
        f"--ref={NOTES}",
        "append",
        "-m",
        figures_line(figures),
        first,
    ).check_returncode()
    git(
        str(repo), "notes", f"--ref={NOTES}", "add", "-m", "rust lint b", third
    ).check_returncode()

    points = main_history(repo, "HEAD")

    assert points == FrozenList((
        Point(first, figures),
        Point(second, None),
        Point(third, None),
    ))
    trend = trend_markdown(points)
    assert f"`{first[:9]}` to `{third[:9]}`" in trend
    assert "(2 of 3 unmeasured)" in trend
    assert f"| Cuts held from power-on | `{MIDDLE}{GAP}{GAP}` | 5 | 5 |" in (
        trend
    )


def test_commits_before_the_first_figures_are_left_out() -> None:
    log = "".join(
        f"{RECORD}{commit}\n{note}\n"
        for commit, note in (
            ("c3", figures_line(Figures(9, 9, 10))),
            ("c2", ""),
            ("c1", figures_line(Figures(1, 0, 30))),
            ("c0", "rust lint a"),
        )
    )
    points = history(log)
    assert FrozenList(point.commit for point in points) == FrozenList((
        "c0",
        "c1",
        "c2",
        "c3",
    ))
    trend = trend_markdown(points)
    assert "`c1` to `c3`" in trend
    assert f"| Decisions game holds | `{HIGH}{GAP}{LOW}` | 30 | 10 |" in (trend)


def test_no_figures_on_main_says_so() -> None:
    assert trend_markdown(history(f"{RECORD}c0\nrust lint a\n")) == NO_FIGURES
    assert trend_markdown(()) == NO_FIGURES


def test_the_trend_shows_only_the_latest_commits() -> None:
    log = "".join(
        f"{RECORD}c{index}\n{figures_line(Figures(index, 0, 1))}\n"
        for index in range(TREND_COMMITS + 5)
    )
    trend = trend_markdown(history(log))
    assert f"The {TREND_COMMITS} commits" in trend


def test_an_unknown_value_list_is_all_gaps() -> None:
    assert sparkline([None, None]) == GAP * 2


def test_the_repository_measures_its_own_figures() -> None:
    figures = measured(ROOT)
    assert figures.decisions > 0
    assert figures.alone <= figures.held
