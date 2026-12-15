from os import devnull, environ
from sys import executable
from typing import Final, final
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from std.collections import FrozenOrderedDict
from std.record import record
from std.result import Err, Ok
lazy from checks.runtime.git import Repository

from sm_tools.ci.core.trend import Figures, noted
from sm_tools.ci.shell import figures
from sm_tools.ci.shell.figures import opened
from sm_tools.shell.git import git

FIXTURE_GIT: Final = FrozenOrderedDict.of({
    "GIT_AUTHOR_NAME": "fixture",
    "GIT_AUTHOR_EMAIL": "fixture@invalid",
    "GIT_COMMITTER_NAME": "fixture",
    "GIT_COMMITTER_EMAIL": "fixture@invalid",
    "GIT_CONFIG_GLOBAL": devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
})
ENVIRONMENT: Final = FrozenOrderedDict.of({**environ, **FIXTURE_GIT})
NOTES: Final = "refs/notes/checks"
FIGURES: Final = Figures(held=12, alone=9, decisions=340)
LINE: Final = "figures held=12 alone=9 decisions=340"
FIGURES_MAIN: Final = (
    "from sm_tools.ci.shell.figures import main; raise SystemExit(main())"
)


def measure(_root: Path) -> Figures:
    return FIGURES


def output(repo: Path, *arguments: str) -> str:
    done = run("git", "-C", str(repo), *arguments, env=ENVIRONMENT)
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


@final
@record
class Pushed:
    origin: Path
    ours: Path
    theirs: Path
    commit: str

    def on_origin(self) -> str:
        note = git(
            str(self.origin), "notes", f"--ref={NOTES}", "show", self.commit
        )
        note.check_returncode()
        return note.stdout.strip()


def at(root: Path) -> Repository:
    found = opened(root)
    assert isinstance(found, Ok)
    return found.value


def noted_on_origin(clone: Path, message: str) -> None:
    git(
        str(clone), "notes", f"--ref={NOTES}", "add", "-f", "-m", message
    ).check_returncode()
    git(str(clone), "push", "-q", "origin", NOTES).check_returncode()


@pytest.fixture
def pushed(tmp_path: Path) -> Pushed:
    origin = tmp_path / "origin.git"
    git(
        str(tmp_path), "init", "-q", "--bare", "-b", "main", str(origin)
    ).check_returncode()
    seeded = tmp_path / "seeded"
    _ = output(tmp_path, "init", "-q", "-b", "main", str(seeded))
    _ = output(seeded, "commit", "-q", "--allow-empty", "-m", "pushed")
    _ = output(seeded, "push", "-q", str(origin), "main")
    ours = tmp_path / "ours"
    theirs = tmp_path / "theirs"
    for clone in (ours, theirs):
        _ = output(tmp_path, "clone", "-q", str(origin), str(clone))
        _ = output(clone, "config", "user.name", "fixture")
        _ = output(clone, "config", "user.email", "fixture@invalid")
    return Pushed(
        origin=origin,
        ours=ours,
        theirs=theirs,
        commit=output(seeded, "rev-parse", "HEAD"),
    )


def test_a_pushed_commit_gets_its_figures_once(pushed: Pushed) -> None:
    noted_on_origin(pushed.theirs, "rust lint .")
    out = figures.record_figures(
        at(pushed.ours), pushed.commit, measure=measure
    )
    assert out == Ok(f"recorded {LINE} for {pushed.commit[:9]}")
    assert pushed.on_origin().splitlines() == ["rust lint .", "", LINE]
    again = figures.record_figures(
        at(pushed.theirs), pushed.commit, measure=measure
    )
    assert again == Ok(f"{pushed.commit[:9]} already records its figures")
    assert pushed.on_origin().count(LINE) == 1
    assert noted(pushed.on_origin()) == FIGURES


def test_a_commit_without_a_note_on_origin_gets_one(pushed: Pushed) -> None:
    _ = figures.record_figures(at(pushed.ours), pushed.commit, measure=measure)
    assert pushed.on_origin().splitlines() == [LINE]


def test_figure_snapshots_keep_the_notes_for_earlier_source_commits(
    pushed: Pushed,
) -> None:
    _ = figures.record_figures(at(pushed.ours), pushed.commit, measure=measure)
    _ = output(pushed.ours, "commit", "-q", "--allow-empty", "-m", "next")
    newer = output(pushed.ours, "rev-parse", "HEAD")
    _ = output(pushed.ours, "push", "-q", "origin", "main")
    _ = figures.record_figures(at(pushed.ours), newer, measure=measure)

    assert output(pushed.origin, "rev-list", "--count", NOTES) == "1"
    assert pushed.on_origin() == LINE
    assert (
        output(pushed.origin, "notes", f"--ref={NOTES}", "show", newer) == LINE
    )


def test_a_notes_push_that_loses_a_race_retries_with_the_latest_note(
    pushed: Pushed,
) -> None:
    def racing(root: Path) -> Figures:
        noted_on_origin(pushed.theirs, "python lint tools")
        return measure(root)

    _ = figures.record_figures(at(pushed.ours), pushed.commit, measure=racing)
    assert pushed.on_origin().splitlines() == ["python lint tools", "", LINE]


def test_a_concurrent_figures_publication_keeps_the_first_figures(
    pushed: Pushed,
) -> None:
    winner = "figures held=1 alone=1 decisions=2"

    def racing(root: Path) -> Figures:
        noted_on_origin(pushed.theirs, winner)
        return measure(root)

    out = figures.record_figures(at(pushed.ours), pushed.commit, measure=racing)
    assert out == Ok(f"{pushed.commit[:9]} already records its figures")
    assert pushed.on_origin() == winner


def test_a_notes_push_origin_keeps_rejecting_fails_by_name(
    pushed: Pushed,
) -> None:
    hook = pushed.origin / "hooks" / "pre-receive"
    _ = hook.write_text("#!/bin/sh\necho busy >&2\nexit 1\n", encoding="utf-8")
    hook.chmod(0o755)
    match figures.record_figures(
        at(pushed.ours), pushed.commit, measure=measure
    ):
        case Err(unrecorded):
            assert f"push {NOTES}: git push failed" in unrecorded.message
        case found:
            pytest.fail(f"recorded {found}")


def test_an_unknown_revision_fails_by_status(pushed: Pushed) -> None:
    done = run(
        executable,
        "-c",
        FIGURES_MAIN,
        "no-such-revision",
        cwd=str(pushed.ours),
        env=ENVIRONMENT,
    )
    assert done.returncode == 1
    assert "no-such-revision" in done.stderr
