from os import devnull, environ
from typing import Final
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from hypothesis import given
from hypothesis.strategies import integers
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.trend import (
    FIGURES_REF,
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

FIXTURE_GIT: Final = FrozenOrderedDict.of({
    "GIT_AUTHOR_NAME": "fixture",
    "GIT_AUTHOR_EMAIL": "fixture@invalid",
    "GIT_COMMITTER_NAME": "fixture",
    "GIT_COMMITTER_EMAIL": "fixture@invalid",
    "GIT_CONFIG_GLOBAL": devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
})
ENVIRONMENT: Final = FrozenOrderedDict.of({**environ, **FIXTURE_GIT})
LOW: Final = LEVELS[:1]
MIDDLE: Final = LEVELS[3:4]
HIGH: Final = LEVELS[-1:]


def output(repo: Path, *arguments: str) -> str:
    done = run("git", "-C", str(repo), *arguments, env=ENVIRONMENT)
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


@pytest.fixture
def three_commits(tmp_path: Path) -> tuple[Path, FrozenList[str]]:
    _ = output(tmp_path, "init", "-q", "-b", "main")
    return tmp_path, FrozenList(
        committed(tmp_path, name) for name in ("one", "two", "three")
    )


def committed(repo: Path, name: str) -> str:
    _ = output(repo, "commit", "-q", "--allow-empty", "-m", name)
    return output(repo, "rev-parse", "HEAD")


@given(integers(0, 10**6), integers(0, 10**6), integers(0, 10**6))
def test_a_figures_line_reads_back_as_its_figures(
    held: int, alone: int, decisions: int
) -> None:
    figures = Figures(held=held, alone=alone, decisions=decisions)
    assert noted(f"rust lint game\n{figures_line(figures)}\n") == figures


def test_a_note_without_figures_is_unmeasured() -> None:
    assert noted("rust lint game\nfigures held=1\n") is None
    assert noted("") is None


def test_a_planted_note_on_one_of_three_commits_leaves_two_gaps(
    three_commits: tuple[Path, FrozenList[str]],
) -> None:
    repo, (first, second, third) = three_commits
    figures = Figures(held=5, alone=3, decisions=40)
    _ = output(
        repo, "notes", f"--ref={FIGURES_REF}", "add", "-m", "rust lint a", first
    )
    _ = output(
        repo,
        "notes",
        f"--ref={FIGURES_REF}",
        "append",
        "-m",
        figures_line(figures),
        first,
    )
    _ = output(
        repo, "notes", f"--ref={FIGURES_REF}", "add", "-m", "rust lint b", third
    )

    points = main_history(repo, "HEAD")

    assert points == FrozenList((
        Point(commit=first, figures=figures),
        Point(commit=second, figures=None),
        Point(commit=third, figures=None),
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
            ("c3", figures_line(Figures(held=9, alone=9, decisions=10))),
            ("c2", ""),
            ("c1", figures_line(Figures(held=1, alone=0, decisions=30))),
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
        f"{RECORD}c{index}\n{figures_line(Figures(held=index, alone=0, decisions=1))}\n"
        for index in range(TREND_COMMITS + 5)
    )
    trend = trend_markdown(history(log))
    assert f"The {TREND_COMMITS} commits" in trend


def test_all_recent_commits_can_be_unmeasured() -> None:
    older = Point(commit="base", figures=Figures(held=1, alone=0, decisions=1))
    recent = FrozenList(
        Point(commit=str(i), figures=None) for i in range(TREND_COMMITS)
    )
    trend = trend_markdown(FrozenList((older, *recent)))
    assert trend.count(f"`{GAP * TREND_COMMITS}` | — | — | — |") == 3


def test_an_unknown_value_list_is_all_gaps() -> None:
    assert sparkline((None, None)) == GAP * 2


def test_the_repository_measures_its_own_figures() -> None:
    figures = measured(ROOT)
    assert figures.decisions > 0
    assert figures.alone <= figures.held
