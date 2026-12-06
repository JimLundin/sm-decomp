import os
from dataclasses import dataclass
lazy from pathlib import Path

import pytest
from ordered.types import FrozenOrderedDict

from sm_tools.ci.core.trend import Figures, noted
from sm_tools.ci.shell.figures import FiguresError, record, run
from sm_tools.lane.shell.land import output
from sm_tools.repository.core.notes import (
    NOTES,
    NOTES_BACKOFF_SECONDS,
    NOTES_TRIES,
)

FIXTURE_GIT = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "fixture",
    "GIT_AUTHOR_EMAIL": "fixture@invalid",
    "GIT_COMMITTER_NAME": "fixture",
    "GIT_COMMITTER_EMAIL": "fixture@invalid",
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
})
FIGURES = Figures(12, 9, 340)
LINE = "figures held=12 alone=9 decisions=340"


def measure(_root: Path) -> Figures:
    return FIGURES


@dataclass(frozen=True, slots=True)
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


def no_pause(_seconds: float) -> None:
    pass


def merged_nothing(_root: Path) -> None:
    return None


@pytest.fixture
def pushed(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Pushed:
    for name, value in FIXTURE_GIT.items():
        monkeypatch.setenv(name, value)
    origin = tmp_path / "origin.git"
    _ = output(tmp_path, "init", "-q", "--bare", "-b", "main", str(origin))
    seeded = tmp_path / "seeded"
    _ = output(tmp_path, "init", "-q", "-b", "main", str(seeded))
    _ = output(seeded, "commit", "-q", "--allow-empty", "-m", "pushed")
    _ = output(seeded, "push", "-q", str(origin), "main")
    clones = (tmp_path / "ours", tmp_path / "theirs")
    for clone in clones:
        _ = output(tmp_path, "clone", "-q", str(origin), str(clone))
    return Pushed(origin, *clones, output(seeded, "rev-parse", "HEAD"))


def test_a_pushed_commit_gets_its_figures_once(pushed: Pushed) -> None:
    noted_on_origin(pushed.theirs, "rust lint .")
    out = record(pushed.ours, pushed.commit, measure, no_pause)
    assert out == f"recorded {LINE} for {pushed.commit[:9]}"
    assert pushed.on_origin().splitlines() == ["rust lint .", "", LINE]
    again = record(pushed.theirs, pushed.commit, measure, no_pause)
    assert again == f"{pushed.commit[:9]} already records its figures"
    assert pushed.on_origin().count(LINE) == 1
    assert noted(pushed.on_origin()) == FIGURES


def test_a_commit_without_a_note_on_origin_gets_one(pushed: Pushed) -> None:
    _ = record(pushed.ours, pushed.commit, measure, no_pause)
    assert pushed.on_origin().splitlines() == [LINE]


def test_a_notes_push_that_loses_a_race_merges_and_retries(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    pauses: list[float] = []

    def racing(root: Path) -> Figures:
        noted_on_origin(pushed.theirs, "python lint tools")
        return measure(root)

    monkeypatch.setattr(
        "sm_tools.ci.shell.figures.merged_from_origin", merged_nothing
    )
    _ = record(pushed.ours, pushed.commit, racing, pauses.append)
    assert pauses == [NOTES_BACKOFF_SECONDS]
    assert pushed.on_origin().splitlines() == [LINE, "python lint tools"]


def test_a_notes_push_origin_keeps_rejecting_fails_by_name(
    pushed: Pushed,
) -> None:
    hook = pushed.origin / "hooks" / "pre-receive"
    _ = hook.write_text("#!/bin/sh\necho busy >&2\nexit 1\n", encoding="utf-8")
    hook.chmod(0o755)
    pauses: list[float] = []
    with pytest.raises(FiguresError, match=f"{NOTES}, rejected {NOTES_TRIES}"):
        _ = record(pushed.ours, pushed.commit, measure, pauses.append)
    assert len(pauses) == NOTES_TRIES - 1


def test_an_unknown_revision_fails_by_status(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.chdir(pushed.ours)
    assert run(("no-such-revision",)) == 1
    assert "no-such-revision" in capsys.readouterr().err
