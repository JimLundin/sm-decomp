from os import devnull, environ
from sys import executable
from typing import Final, final
lazy from collections.abc import Callable
lazy from pathlib import Path

import pytest
from std.collections import FrozenOrderedDict
from std.record import record

from sm_tools.ci.core.trend import Figures, noted
from sm_tools.ci.shell import figures
from sm_tools.ci.shell.figures import FiguresError, opened
from sm_tools.shell.process import run

FIXTURE_GIT: Final = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "fixture",
    "GIT_AUTHOR_EMAIL": "fixture@invalid",
    "GIT_COMMITTER_NAME": "fixture",
    "GIT_COMMITTER_EMAIL": "fixture@invalid",
    "GIT_CONFIG_GLOBAL": devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
})
ENVIRONMENT: Final = FrozenOrderedDict({**environ, **FIXTURE_GIT})
NOTES: Final = "refs/notes/checks"
FIGURES: Final = Figures(12, 9, 340)
LINE: Final = "figures held=12 alone=9 decisions=340"
FIGURES_MAIN: Final = (
    "from sm_tools.ci.shell.figures import main; raise SystemExit(main())"
)


def measure(_root: Path) -> Figures:
    return FIGURES


def output(repo: Path, *arguments: str) -> str:
    done = run(("git", "-C", str(repo), *arguments), environment=ENVIRONMENT)
    assert done.status == 0, done.output()
    return done.stdout.decode().strip()


def recorded(
    clone: Path, commit: str, measure: Callable[[Path], Figures]
) -> str:
    return figures.record(
        opened(clone), commit, measure, environment=ENVIRONMENT
    )


@final
@record
class Pushed:
    origin: Path
    ours: Path
    theirs: Path
    commit: str

    def on_origin(self) -> str:
        return output(
            self.origin, "notes", f"--ref={NOTES}", "show", self.commit
        )


def noted_on_origin(clone: Path, message: str) -> None:
    _ = output(clone, "notes", f"--ref={NOTES}", "add", "-f", "-m", message)
    _ = output(clone, "push", "-q", "origin", NOTES)


@pytest.fixture
def pushed(tmp_path: Path) -> Pushed:
    origin = tmp_path / "origin.git"
    _ = output(tmp_path, "init", "-q", "--bare", "-b", "main", str(origin))
    seeded = tmp_path / "seeded"
    _ = output(tmp_path, "init", "-q", "-b", "main", str(seeded))
    _ = output(seeded, "commit", "-q", "--allow-empty", "-m", "pushed")
    _ = output(seeded, "push", "-q", str(origin), "main")
    ours = tmp_path / "ours"
    theirs = tmp_path / "theirs"
    for clone in (ours, theirs):
        _ = output(tmp_path, "clone", "-q", str(origin), str(clone))
    return Pushed(
        origin=origin,
        ours=ours,
        theirs=theirs,
        commit=output(seeded, "rev-parse", "HEAD"),
    )


def test_a_pushed_commit_gets_its_figures_once(pushed: Pushed) -> None:
    noted_on_origin(pushed.theirs, "rust lint .")
    out = recorded(pushed.ours, pushed.commit, measure)
    assert out == f"recorded {LINE} for {pushed.commit[:9]}"
    assert pushed.on_origin().splitlines() == ["rust lint .", "", LINE]
    again = recorded(pushed.theirs, pushed.commit, measure)
    assert again == f"{pushed.commit[:9]} already records its figures"
    assert pushed.on_origin().count(LINE) == 1
    assert noted(pushed.on_origin()) == FIGURES


def test_a_commit_without_a_note_on_origin_gets_one(pushed: Pushed) -> None:
    _ = recorded(pushed.ours, pushed.commit, measure)
    assert pushed.on_origin().splitlines() == [LINE]


def test_a_notes_push_that_loses_a_race_merges_and_retries(
    pushed: Pushed,
) -> None:
    def racing(root: Path) -> Figures:
        noted_on_origin(pushed.theirs, "python lint tools")
        return measure(root)

    _ = recorded(pushed.ours, pushed.commit, racing)
    assert pushed.on_origin().splitlines() == [LINE, "python lint tools"]


def test_a_notes_push_origin_keeps_rejecting_fails_by_name(
    pushed: Pushed,
) -> None:
    hook = pushed.origin / "hooks" / "pre-receive"
    _ = hook.write_text("#!/bin/sh\necho busy >&2\nexit 1\n", encoding="utf-8")
    hook.chmod(0o755)
    with pytest.raises(FiguresError, match=f"push {NOTES}: git push failed"):
        _ = recorded(pushed.ours, pushed.commit, measure)


def test_an_unknown_revision_fails_by_status(pushed: Pushed) -> None:
    done = run(
        (executable, "-c", FIGURES_MAIN, "no-such-revision"),
        cwd=pushed.ours,
        environment=ENVIRONMENT,
    )
    assert done.status == 1
    assert "no-such-revision" in done.stderr.decode()
