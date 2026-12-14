import os
from dataclasses import dataclass
lazy from pathlib import Path

import pytest
from checks.runtime.git import git
from std.collections import FrozenOrderedDict
from std.result import Err, Ok
lazy from checks.runtime.git import Repository

from sm_tools.ci.core.trend import Figures, noted
from sm_tools.ci.shell.figures import opened, record, run

FIXTURE_GIT = FrozenOrderedDict.of({
    "GIT_AUTHOR_NAME": "fixture",
    "GIT_AUTHOR_EMAIL": "fixture@invalid",
    "GIT_COMMITTER_NAME": "fixture",
    "GIT_COMMITTER_EMAIL": "fixture@invalid",
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
})
NOTES = "refs/notes/checks"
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
def pushed(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Pushed:
    for name, value in FIXTURE_GIT.items():
        monkeypatch.setenv(name, value)
    origin = tmp_path / "origin.git"
    git(
        str(tmp_path), "init", "-q", "--bare", "-b", "main", str(origin)
    ).check_returncode()
    seeded = tmp_path / "seeded"
    git(
        str(tmp_path), "init", "-q", "-b", "main", str(seeded)
    ).check_returncode()
    git(
        str(seeded), "commit", "-q", "--allow-empty", "-m", "pushed"
    ).check_returncode()
    git(str(seeded), "push", "-q", str(origin), "main").check_returncode()
    clones = (tmp_path / "ours", tmp_path / "theirs")
    for clone in clones:
        git(
            str(tmp_path), "clone", "-q", str(origin), str(clone)
        ).check_returncode()
    head = git(str(seeded), "rev-parse", "HEAD")
    head.check_returncode()
    return Pushed(origin, *clones, head.stdout.strip())


def test_a_pushed_commit_gets_its_figures_once(pushed: Pushed) -> None:
    noted_on_origin(pushed.theirs, "rust lint .")
    out = record(at(pushed.ours), pushed.commit, measure)
    assert out == Ok(f"recorded {LINE} for {pushed.commit[:9]}")
    assert pushed.on_origin().splitlines() == ["rust lint .", "", LINE]
    again = record(at(pushed.theirs), pushed.commit, measure)
    assert again == Ok(f"{pushed.commit[:9]} already records its figures")
    assert pushed.on_origin().count(LINE) == 1
    assert noted(pushed.on_origin()) == FIGURES


def test_a_commit_without_a_note_on_origin_gets_one(pushed: Pushed) -> None:
    _ = record(at(pushed.ours), pushed.commit, measure)
    assert pushed.on_origin().splitlines() == [LINE]


def test_a_notes_push_that_loses_a_race_merges_and_retries(
    pushed: Pushed,
) -> None:
    def racing(root: Path) -> Figures:
        noted_on_origin(pushed.theirs, "python lint tools")
        return measure(root)

    _ = record(at(pushed.ours), pushed.commit, racing)
    assert pushed.on_origin().splitlines() == [LINE, "python lint tools"]


def test_a_notes_push_origin_keeps_rejecting_fails_by_name(
    pushed: Pushed,
) -> None:
    hook = pushed.origin / "hooks" / "pre-receive"
    _ = hook.write_text("#!/bin/sh\necho busy >&2\nexit 1\n", encoding="utf-8")
    hook.chmod(0o755)
    match record(at(pushed.ours), pushed.commit, measure):
        case Err(unrecorded):
            assert f"push {NOTES}: git push failed" in unrecorded.message
        case found:
            pytest.fail(f"recorded {found}")


def test_an_unknown_revision_fails_by_status(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.chdir(pushed.ours)
    assert run(("no-such-revision",)) == 1
    assert "no-such-revision" in capsys.readouterr().err
