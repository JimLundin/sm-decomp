import sys
from dataclasses import dataclass
lazy from pathlib import Path

import pytest
from ordered import FrozenList

from sm_tools.lane.core.stack import (
    Stack,
    StackError,
    Step,
    above,
    from_toml,
    to_toml,
)
from sm_tools.lane.shell.stack import read, restack, run, stack_file, write
from sm_tools.shell.process import git_out

IDENTITY = FrozenList((
    "-c",
    "user.name=stack",
    "-c",
    "user.email=stack@invalid",
))
GATE = FrozenList((
    sys.executable,
    "-c",
    "print('PROOF /p.toml'); print('GATE OK x y')",
))
FAILING = FrozenList((sys.executable, "-c", "raise SystemExit(1)"))


@dataclass(frozen=True, slots=True)
class Repo:
    root: Path
    main: Path

    @staticmethod
    def git(place: Path, *arguments: str) -> str:
        return git_out(*IDENTITY, *arguments, cwd=place).strip()

    def commit(self, place: Path, name: str, text: str) -> str:
        _ = (place / name).write_text(text, encoding="utf-8")
        _ = self.git(place, "add", name)
        _ = self.git(place, "commit", "-q", "-m", f"{name}: {text}")
        return self.git(place, "rev-parse", "HEAD")

    def step(self, branch: str, start: str) -> Path:
        path = self.root / branch.replace("/", "-")
        _ = self.git(
            self.main, "worktree", "add", "-q", "-b", branch, str(path), start
        )
        return path


@pytest.fixture
def repo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Repo:
    monkeypatch.setenv("TEMP", str(tmp_path))
    main = tmp_path / "main"
    main.mkdir()
    made = Repo(tmp_path, main)
    _ = git_out("init", "-q", "-b", "main", str(main))
    _ = made.commit(main, "base.txt", "base")
    _ = made.git(main, "update-ref", "refs/remotes/origin/main", "main")
    monkeypatch.chdir(main)
    stack_file("front").parent.mkdir(parents=True)
    return made


def two_steps(repo: Repo) -> tuple[Path, Path]:
    lower = repo.step("lane/title", "main")
    _ = repo.commit(lower, "title.txt", "one")
    upper = repo.step("lane/file-select", "lane/title")
    _ = repo.commit(upper, "select.txt", "two")
    write(
        "front",
        Stack(
            "origin/main",
            FrozenList((Step("lane/title"), Step("lane/file-select"))),
        ),
    )
    return lower, upper


def test_a_stack_round_trips() -> None:
    stack = Stack(
        "origin/main",
        FrozenList((
            Step("lane/title", "Title", "/b/title.md", "1089", "a" * 40),
            Step("lane/options"),
        )),
    )
    assert from_toml(to_toml(stack)) == stack


@pytest.mark.parametrize(
    "source",
    [
        "",
        "[[step]]\ntitle = 'no branch'\n",
        "[[step]]\nbranch='a'\n[[step]]\nbranch='a'\n",
    ],
)
def test_a_malformed_stack_is_refused(source: str) -> None:
    with pytest.raises(StackError):
        _ = from_toml(source)


def test_restacking_from_a_step_moves_only_the_steps_above_it() -> None:
    stack = Stack(
        "origin/main", FrozenList(Step(name) for name in ("a", "b", "c"))
    )
    assert list(above(stack, "a")) == [1, 2]
    assert list(above(stack, None)) == [0, 1, 2]
    with pytest.raises(StackError):
        _ = above(stack, "z")


def test_a_changed_lower_step_carries_the_steps_above_it(repo: Repo) -> None:
    lower, upper = two_steps(repo)
    _ = restack("front", None, GATE)
    new = repo.commit(lower, "title.txt", "one, reviewed")
    assert restack("front", "lane/title", GATE) == 0
    assert repo.git(upper, "merge-base", "HEAD", new) == new
    assert (upper / "select.txt").read_text(encoding="utf-8") == "two"
    assert (upper / "title.txt").read_text(encoding="utf-8") == "one, reviewed"
    assert read("front").steps[1].onto == new
    changed = repo.git(upper, "diff", "--name-only", "lane/title", "HEAD")
    assert changed == "select.txt"


def test_a_conflicting_step_stops_and_names_its_worktree(repo: Repo) -> None:
    lower, upper = two_steps(repo)
    _ = restack("front", None, GATE)
    _ = repo.commit(upper, "title.txt", "upper's edit")
    _ = repo.commit(lower, "title.txt", "lower's edit")
    with pytest.raises(StackError, match="conflicts with the step below"):
        _ = restack("front", "lane/title", GATE)
    _ = repo.git(upper, "rebase", "--abort")


def test_a_failed_gate_stops_the_restack(repo: Repo) -> None:
    _ = two_steps(repo)
    with pytest.raises(StackError, match="the gate failed"):
        _ = restack("front", None, FAILING)


def test_a_held_worktree_is_not_rebased(repo: Repo) -> None:
    _, upper = two_steps(repo)
    _ = (upper / "unsaved.txt").write_text("x", encoding="utf-8")
    with pytest.raises(StackError, match="uncommitted changes"):
        _ = restack("front", "lane/title", GATE)


def test_landing_a_step_without_a_title_stops_before_any_push(
    repo: Repo, capsys: pytest.CaptureFixture[str]
) -> None:
    _ = two_steps(repo)
    assert run(("land", "front")) == 1
    err = capsys.readouterr().err
    assert "lane/title has no title or body to land with" in err


def test_show_names_each_step(
    repo: Repo, capsys: pytest.CaptureFixture[str]
) -> None:
    _ = two_steps(repo)
    assert run(("show", "front")) == 0
    rows = capsys.readouterr().out.splitlines()
    assert [row.split()[0] for row in rows] == [
        "lane/title",
        "lane/file-select",
    ]
    assert all("not on main  unproved" in row for row in rows)
