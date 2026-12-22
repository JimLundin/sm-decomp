from fcntl import LOCK_EX, flock
from json import dumps
from sys import executable
from typing import Final, Literal, final
lazy from collections.abc import Iterable
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Err, catching

from sm_tools.core.lane.land import (
    PR_TRIES,
    LandingError,
    Proof,
    RunListingError,
    WorkflowRun,
    proving,
)
from sm_tools.core.lane.worktree import LANE_MAX, Limits
from sm_tools.shell.application.lane.github import ci_run
from sm_tools.shell.interfaces.git import git
from sm_tools.shell.interfaces.lane.land import (
    Landing,
    Revision,
    land,
    pick,
    remove_local,
)
from sm_tools.shell.interfaces.lane.worktree import BuildResources
from tests.samples import FIXTURES


def output(repo: Path, *arguments: str) -> str:
    done = git(str(repo), *arguments)
    done.check_returncode()
    return done.stdout.strip()


FIXTURE_LIMITS: Final = Limits(reserve=0, lane=0, most=LANE_MAX)
NOTE: Final = "refs/notes/librarian-outcomes"
RECORD: Final = FrozenList((
    "git",
    "notes",
    f"--ref={NOTE}",
    "add",
    "-f",
    "-m",
    "a pass",
))
RECORDING: Final = FrozenList((
    RECORD,
    FrozenList(("git", "push", "-q", "origin", NOTE)),
))
FAIL: Final = FrozenList((executable, "-c", "raise SystemExit(3)"))
FAILING: Final = FrozenList((FAIL,))
NO_NOTES: Final = FrozenList((FrozenList((executable, "-c", "pass")),))
STALE_HEAD: Final = "0" * 40
SHRINKS: Final = "engine change -2 since 0123456789\n"
GROWS: Final = "engine change +2 since 0123456789\n"


@final
@record
class Behaviour:
    creates_after: int = 0
    state: str = "success"
    stale: int = 0
    failures: int = 0
    listing: str | None = None
    interrupts: bool = False


PLAIN: Final = Behaviour()


@final
class FakeGitHub:
    def __init__(self, repo: Path, *, behaviour: Behaviour = PLAIN) -> None:
        self.repo: Path = repo
        self.creates_after: int = behaviour.creates_after
        self.state: str = behaviour.state
        self.stale: int = behaviour.stale
        self.failures: int = behaviour.failures
        self.listing: str | None = behaviour.listing
        self.interrupts: bool = behaviour.interrupts
        self.prs: FrozenOrderedDict[str, int] = FrozenOrderedDict()
        self.comments: FrozenList[int] = FrozenList()
        self.noted_before_pr: FrozenList[bool] = FrozenList()

    def open_pr(self, branch: str) -> int | None:
        return self.prs.get(branch)

    def create_pr(self, branch: str, *, title: str, body_file: Path) -> None:
        assert title
        assert body_file.name
        notes = output(
            self.repo, "ls-remote", "origin", "refs/notes/librarian-outcomes"
        )
        self.noted_before_pr = FrozenList((*self.noted_before_pr, bool(notes)))
        if self.creates_after:
            self.creates_after -= 1
            return
        self.prs |= FrozenOrderedDict.of({branch: len(self.prs) + 1})

    def pr_head(self, pr: int) -> str:
        if self.failures:
            self.failures -= 1
            message = "gh pr view: connection reset"
            raise LandingError(message=message)
        if self.stale:
            self.stale -= 1
            return STALE_HEAD
        branch = next(b for b, n in self.prs.items() if n == pr)
        return output(self.repo, "rev-parse", f"origin/{branch}")

    def ci(self, branch: str, *, head: str) -> WorkflowRun | None:
        if self.listing is not None:
            return ci_run(self.listing, head=head)
        pushed = output(self.repo, "rev-parse", f"origin/{branch}")
        return (
            WorkflowRun(
                head=head,
                status="completed",
                conclusion=self.state,
                event="pull_request",
            )
            if pushed == head and self.state != "pending"
            else None
        )

    def comment(self, pr: int, *, body: str) -> None:
        assert body
        if self.interrupts:
            raise KeyboardInterrupt
        self.comments = FrozenList((*self.comments, pr))


@final
@record
class Options:
    after: str | None = None
    dry_run: bool = False
    checks: FrozenList[FrozenList[str]] = RECORDING
    volume: str | LandingError = SHRINKS


def commit(path: Path, name: str) -> str:
    _ = (path / name).write_text(name + "\n", encoding="utf-8")
    _ = output(path, "add", name)
    _ = output(path, "commit", "-q", "-m", name)
    return output(path, "rev-parse", "HEAD")


@final
class Fixture:
    def __init__(
        self,
        *,
        root: Path,
        origin: Path,
        repo: Path,
        capsys: pytest.CaptureFixture[str],
    ) -> None:
        self.root: Final = root
        self.origin: Final = origin
        self.repo: Final = repo
        self.capsys: Final = capsys

    def lane(self, branch: str, start: str, *files: str) -> Path:
        path = self.root / branch.replace("/", "-")
        _ = output(
            self.repo, "worktree", "add", "-q", "-b", branch, str(path), start
        )
        for name in files:
            _ = commit(path, name)
        _ = output(path, "push", "-q", "origin", branch)
        return path

    def run_land(
        self,
        name: str,
        lanes: Iterable[str],
        github: FakeGitHub,
        options: Options | None = None,
    ) -> tuple[int, str]:
        chosen = options or Options()
        title = None if chosen.dry_run else "Title"
        _ = (self.root / "body.md").write_text("The body.\n", encoding="utf-8")
        landing = Landing(
            repo=self.repo,
            name=name,
            lanes=FrozenList(lanes),
            after=chosen.after,
            title=title,
            body_file=self.root / "body.md",
            scratch_root=self.root,
            resources=BuildResources(
                seed=self.root / "seed", limits=FIXTURE_LIMITS
            ),
        )

        def checks(revision: Revision) -> Proof:
            assert revision.base
            return Proof(commands=NO_NOTES if chosen.dry_run else chosen.checks)

        def volume(revision: Revision) -> str:
            assert revision.base
            match chosen.volume:
                case LandingError() as error:
                    raise error
                case text:
                    return text

        def wait() -> None:
            pass

        match catching(LandingError)(land)(
            landing,
            github=github,
            checks=checks,
            wait=wait,
            volume=volume,
        ):
            case Err(error):
                return error.code, f"{self.capsys.readouterr().out}{error}\n"
            case _:
                return 0, self.capsys.readouterr().out

    def main_tip(self) -> str:
        return output(self.origin, "rev-parse", "main")


@pytest.fixture
def fixture(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> Fixture:
    origin = tmp_path / "origin.git"
    repo = tmp_path / "repo"
    _ = output(tmp_path, "init", "-q", "--bare", "-b", "main", str(origin))
    _ = output(tmp_path, "init", "-q", "-b", "main", str(repo))
    _ = output(repo, "config", "user.name", "Fixture")
    _ = output(repo, "config", "user.email", "fixture@invalid")
    _ = output(repo, "config", "commit.gpgsign", "false")
    made = Fixture(root=tmp_path, origin=origin, repo=repo, capsys=capsys)
    _ = commit(repo, "base.txt")
    _ = output(repo, "remote", "add", "origin", str(origin))
    _ = output(repo, "push", "-q", "-u", "origin", "main")
    _ = output(repo, "fetch", "-q", "origin")
    return made


def runs(*rows: WorkflowRun) -> str:
    listing = FrozenList(
        FrozenOrderedDict.of({
            "headSha": row.head,
            "databaseId": 17,
            "status": row.status,
            "conclusion": row.conclusion,
            "event": row.event,
        })
        for row in rows
    )
    return dumps(listing, default=dict)


def test_lands_lanes_and_removes_only_landed_ones(fixture: Fixture) -> None:
    first = fixture.lane("lane/a", "main", "a1.txt", "a2.txt")
    stacked = fixture.lane("lane/b", "lane/a", "b.txt")
    dirty = fixture.lane("lane/c", "main", "c.txt")
    _ = (dirty / "notes.txt").write_text("unsaved\n", encoding="utf-8")
    moved = fixture.lane("lane/d", "main", "d.txt")
    github = FakeGitHub(fixture.repo)
    _ = commit(moved, "unpushed.txt")
    _ = output(fixture.repo, "config", "user.name", "Landing operator")
    _ = output(fixture.repo, "config", "user.email", "operator@invalid")
    code, out = fixture.run_land(
        "batch", ("lane/a", "lane/b", "lane/c", "lane/d"), github
    )
    assert code == 0, out
    assert_landing_history(fixture.origin)
    assert github.comments == (1,)
    assert not (first.exists())
    assert not (stacked.exists())
    assert dirty.exists()
    assert moved.exists()
    assert f"kept {dirty}: it has uncommitted changes" in out
    assert "kept lane/d" in out
    assert_retained_branches(fixture.repo)


def assert_landing_history(origin: Path) -> None:
    landed = output(origin, "log", "--format=%s", "main").split()
    assert FrozenList(landed) == (
        "d.txt",
        "c.txt",
        "b.txt",
        "a2.txt",
        "a1.txt",
        "base.txt",
    )
    committers = output(
        origin, "log", "-2", "--format=%cn <%ce>", "main"
    ).splitlines()
    assert (
        FrozenList(committers) == ("Landing operator <operator@invalid>",) * 2
    )


def assert_retained_branches(repo: Path) -> None:
    branches = output(
        repo,
        "for-each-ref",
        "--format=%(refname)",
        "refs/heads",
        "refs/remotes",
    )
    assert FrozenList(
        sorted(ref for ref in branches.split() if not ref.endswith("/HEAD"))
    ) == (
        "refs/heads/lane/c",
        "refs/heads/lane/d",
        "refs/heads/main",
        "refs/remotes/origin/lane/c",
        "refs/remotes/origin/main",
    )


def conflicting_lanes(fixture: Fixture) -> None:
    one = fixture.lane("lane/one", "main", "same.txt")
    _ = (one / "same.txt").write_text("one\n", encoding="utf-8")
    _ = output(one, "commit", "-qam", "one edits")
    _ = output(one, "push", "-q", "origin", "lane/one")
    two = fixture.lane("lane/two", "main")
    _ = (two / "same.txt").write_text("two\n", encoding="utf-8")
    _ = output(two, "add", "same.txt")
    _ = output(two, "commit", "-qm", "two adds")
    _ = commit(two, "after.txt")
    _ = output(two, "push", "-q", "origin", "lane/two")


def test_a_conflict_stops_and_a_rerun_continues_after_its_resolution(
    fixture: Fixture,
) -> None:
    conflicting_lanes(fixture)
    github = FakeGitHub(fixture.repo)
    code, out = fixture.run_land("conflict", ("lane/one", "lane/two"), github)
    assert code == 2, out
    assert "same.txt" in out
    worktree = fixture.root / "collab" / "land-conflict"
    _ = (worktree / "same.txt").write_text("both\n", encoding="utf-8")
    _ = output(worktree, "add", "same.txt")
    _ = output(worktree, "-c", "core.editor=true", "cherry-pick", "--continue")
    resumed, resumed_out = fixture.run_land(
        "conflict", ("lane/one", "lane/two"), github
    )
    assert resumed == 0, resumed_out
    subjects = output(fixture.origin, "log", "--format=%s", "main").splitlines()
    assert subjects == [
        "after.txt",
        "two adds",
        "one edits",
        "same.txt",
        "base.txt",
    ]
    assert "kept lane/two" in resumed_out


def test_a_failed_check_names_its_status_and_pushes_nothing(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "crash", ("lane/a",), FakeGitHub(fixture.repo), Options(checks=FAILING)
    )
    assert code == 1, out
    assert "failed with status 3; no landing branch was pushed" in out
    refs = output(fixture.origin, "for-each-ref", "--format=%(refname)")
    assert "refs/heads/land/crash" not in refs.split()


def test_retries_the_pr_and_refuses_when_none_opens(fixture: Fixture) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "late",
        ("lane/a",),
        FakeGitHub(fixture.repo, behaviour=Behaviour(creates_after=2)),
    )
    assert code == 0, out
    before = fixture.main_tip()
    _ = fixture.lane("lane/b", "main", "b.txt")
    never, never_out = fixture.run_land(
        "never",
        ("lane/b",),
        FakeGitHub(fixture.repo, behaviour=Behaviour(creates_after=PR_TRIES)),
    )
    assert never == 1, never_out
    assert "no PR" in never_out
    assert fixture.main_tip() == before


def test_a_red_run_or_a_moved_main_lands_nothing(fixture: Fixture) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    before = fixture.main_tip()
    code, out = fixture.run_land(
        "red",
        ("lane/a",),
        FakeGitHub(fixture.repo, behaviour=Behaviour(state="failure")),
    )
    assert (code, fixture.main_tip()) == (4, before), out
    _ = fixture.lane("lane/b", "main", "b.txt")
    github = FakeGitHub(fixture.repo)
    _ = output(fixture.repo, "fetch", "-q", "origin")
    pick(
        Landing(
            repo=fixture.repo,
            name="moved",
            lanes=FrozenList(("lane/b",)),
            after=None,
            scratch_root=fixture.root,
            resources=BuildResources(
                seed=fixture.root / "seed", limits=FIXTURE_LIMITS
            ),
        )
    )
    moved = fixture.lane("lane/other", "main", "other.txt")
    _ = output(moved, "push", "-q", "origin", "HEAD:main")
    moved_code, moved_out = fixture.run_land("moved", ("lane/b",), github)
    assert moved_code == 3, moved_out


def test_after_builds_on_an_earlier_landing_and_waits_for_it(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    _ = fixture.lane("lane/b", "lane/a", "b.txt")
    _ = output(fixture.repo, "fetch", "-q", "origin")
    earlier = output(fixture.repo, "rev-parse", "origin/lane/a")
    before = fixture.main_tip()
    code, out = fixture.run_land(
        "stacked", ("lane/b",), FakeGitHub(fixture.repo), Options(after=earlier)
    )
    assert (code, fixture.main_tip()) == (5, before), out
    assert f"waits for {earlier[:9]}" in out
    _ = output(fixture.repo, "push", "-q", "origin", f"{earlier}:main")
    landed, landed_out = fixture.run_land(
        "stacked", ("lane/b",), FakeGitHub(fixture.repo), Options(after=earlier)
    )
    assert landed == 0, landed_out
    assert output(fixture.origin, "log", "-1", "--format=%s", "main") == "b.txt"


def test_a_dry_run_pushes_nothing_and_names_what_landing_would_remove(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    before = output(fixture.origin, "for-each-ref")
    code, out = fixture.run_land(
        "dry", ("lane/a",), FakeGitHub(fixture.repo), Options(dry_run=True)
    )
    assert code == 0, out
    assert output(fixture.origin, "for-each-ref") == before
    assert "would remove origin/lane/a" in out
    assert (fixture.root / "lane-a").exists()


def test_a_growing_landing_prints_its_volume_and_reaches_main(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "growth", ("lane/a",), FakeGitHub(fixture.repo), Options(volume=GROWS)
    )
    assert code == 0, out
    assert GROWS in out
    assert output(fixture.origin, "log", "-1", "--format=%s", "main") == "a.txt"


def test_a_landing_reaches_main_when_volume_reporting_fails(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    measurement_error = LandingError("measurement failed")
    code, out = fixture.run_land(
        "report-error",
        ("lane/a",),
        FakeGitHub(fixture.repo),
        Options(volume=measurement_error),
    )
    assert code == 0, out
    assert output(fixture.origin, "log", "-1", "--format=%s", "main") == "a.txt"


def test_ci_run_reads_only_the_pull_request_run_on_the_head() -> None:
    assert ci_run(runs(), head="h") is None
    listing = runs(
        WorkflowRun(
            head="old",
            status="completed",
            conclusion="success",
            event="pull_request",
        ),
        WorkflowRun(
            head="h", status="completed", conclusion="success", event="push"
        ),
        WorkflowRun(
            head="h", status="in_progress", conclusion="", event="pull_request"
        ),
        WorkflowRun(
            head="h",
            status="completed",
            conclusion="success",
            event="pull_request",
        ),
    )
    assert ci_run(listing, head="h") == WorkflowRun(
        head="h", status="in_progress", conclusion="", event="pull_request"
    )


@pytest.mark.parametrize(
    "listing",
    FrozenList((
        '{"runs": []}',
        '[{"headSha": "h"}]',
        '[{"headSha": "h", "status": null, "conclusion": "", "event": "push"}]',
    )),
)
def test_malformed_run_listings_are_refused(listing: str) -> None:
    with pytest.raises(RunListingError):
        _ = ci_run(listing, head="h")


def test_rate_limit_page_is_refused_as_a_run_listing() -> None:
    listing = (FIXTURES / "rate-limited.html").read_text(encoding="utf-8")
    with pytest.raises(RunListingError):
        _ = ci_run(listing, head="h")


def test_a_bad_head_rejects_the_run_listing() -> None:
    listing = '[{"headSha": 1, "status": "", "conclusion": "", "event": ""}]'
    with pytest.raises(RunListingError):
        _ = ci_run(listing, head="h")


def test_a_malformed_run_listing_stops_the_wait_at_once(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    before = fixture.main_tip()
    github = FakeGitHub(fixture.repo, behaviour=Behaviour(listing="garbled"))
    code, out = fixture.run_land("garbled", ("lane/a",), github)
    assert (code, fixture.main_tip()) == (1, before), out
    assert "is not ready" not in out


def test_a_landing_worktree_git_refuses_stops_with_its_reason(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    _ = output(fixture.repo, "branch", "land/taken", "main")
    code, out = fixture.run_land("taken", ("lane/a",), FakeGitHub(fixture.repo))
    assert code == 1, out
    *_, last = out.splitlines()
    assert "could not add the landing worktree" in last


def test_waits_through_a_stale_head_and_transient_gh_failures(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "slow",
        ("lane/a",),
        FakeGitHub(fixture.repo, behaviour=Behaviour(stale=2, failures=2)),
    )
    assert code == 0, out
    assert "waits for GitHub to show" in out
    assert "is not ready: gh pr view: connection reset" in out
    assert output(fixture.origin, "log", "-1", "--format=%s", "main") == "a.txt"


def test_a_rerun_after_landing_goes_straight_to_cleanup(
    fixture: Fixture,
) -> None:
    path = fixture.lane("lane/a", "main", "a.txt")
    with pytest.raises(KeyboardInterrupt):
        _ = fixture.run_land(
            "again",
            ("lane/a",),
            FakeGitHub(fixture.repo, behaviour=Behaviour(interrupts=True)),
        )
    landed = fixture.main_tip()
    code, out = fixture.run_land(
        "again", ("lane/a",), FakeGitHub(fixture.repo), Options(checks=FAILING)
    )
    assert code == 0, out
    assert f"land/again at {landed[:9]} is on main" in out
    assert not path.exists()
    assert not (fixture.root / "collab" / "land-again").exists()
    assert not output(fixture.repo, "branch", "--list", "lane/a", "land/again")


def test_skips_a_pick_main_already_has(fixture: Fixture) -> None:
    resolved = fixture.lane("lane/z", "main", "z.txt")
    _ = output(fixture.repo, "cherry-pick", "lane/z")
    _ = (fixture.repo / "z.txt").write_text("resolved\n", encoding="utf-8")
    _ = output(fixture.repo, "commit", "-q", "--amend", "-a", "--no-edit")
    _ = output(fixture.repo, "push", "-q", "origin", "main")
    both, one = fixture.lane("lane/a", "main"), fixture.lane("lane/b", "main")
    for path, names in ((both, ("x.txt", "y.txt")), (one, ("x.txt",))):
        for name in names:
            _ = (path / name).write_text("same\n", encoding="utf-8")
        _ = output(path, "add", *names)
        _ = output(path, "commit", "-qm", " ".join(names))
        _ = output(path, "push", "-q", "origin", path.name.replace("-", "/"))
    code, out = fixture.run_land(
        "empty", ("lane/z", "lane/a", "lane/b"), FakeGitHub(fixture.repo)
    )
    assert code == 0, out
    picked = "".join(
        line for line in out.splitlines() if line.startswith("picked")
    )
    assert "lane/z" not in picked
    assert "lane/b: main already has its change" in out
    subjects = output(fixture.origin, "log", "--format=%s", "main").splitlines()
    assert subjects == ["x.txt y.txt", "z.txt", "base.txt"]
    assert resolved.exists()


def test_ignored_files_outside_target_keep_a_worktree(fixture: Fixture) -> None:
    kept = fixture.lane("lane/a", "main", "a.txt")
    removed = fixture.lane("lane/b", "main", "b.txt")
    _ = (fixture.repo / ".git" / "info" / "exclude").write_text(
        "*.sfc\n/target\n__pycache__/\n/.venv/\n/uv.lock\n", encoding="utf-8"
    )
    _ = (kept / "game.sfc").write_bytes(b"rom")
    for path in (
        removed / "target" / "debug" / "out",
        removed / "tools" / "__pycache__" / "x.pyc",
        removed / ".venv" / "bin" / "python",
        removed / "uv.lock",
    ):
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_bytes(b"build")
    code, out = fixture.run_land(
        "ignored", ("lane/a", "lane/b"), FakeGitHub(fixture.repo)
    )
    assert code == 0, out
    assert f"kept {kept}: it has ignored files outside target/: game.sfc" in out
    assert (kept / "game.sfc").exists()
    assert not removed.exists()


def nested_checkout(
    fixture: Fixture,
    *,
    lane: Path,
    kind: Literal["ordinary", "linked"],
) -> tuple[Path, Path]:
    _ = (fixture.repo / ".git/info/exclude").write_text(
        "/target\n", encoding="utf-8"
    )
    nested = lane / "target/proofs/nested checkout"
    nested.parent.mkdir(parents=True)
    repository = fixture.root / "foreign" if kind == "linked" else nested
    _ = output(fixture.repo, "clone", "-q", str(fixture.repo), str(repository))
    if kind == "linked":
        _ = output(repository, "worktree", "add", "-q", "--detach", str(nested))
    _ = (nested / "notes.txt").write_text("uncommitted\n", encoding="utf-8")
    assert not output(lane, "status", "--porcelain")
    return nested, repository


@pytest.mark.parametrize("kind", FrozenList(("ordinary", "linked")))
def test_landing_keeps_nested_git_checkout_until_moved(
    fixture: Fixture,
    kind: Literal["ordinary", "linked"],
) -> None:
    lane = fixture.lane("lane/a", "main", "a.txt")
    nested, repository = nested_checkout(fixture, lane=lane, kind=kind)

    github = FakeGitHub(fixture.repo)
    dry_status, planned = fixture.run_land(
        "nested", ("lane/a",), github, Options(dry_run=True)
    )
    code, out = fixture.run_land("nested", ("lane/a",), github)

    assert (dry_status, code) == (0, 0), planned + out
    assert (nested / "notes.txt").read_text("utf-8") == "uncommitted\n"
    assert output(nested, "rev-parse", "--show-toplevel") == str(nested)
    assert str(nested) in planned
    assert str(nested) in out
    assert output(fixture.repo, "rev-parse", "lane/a") == output(
        fixture.origin, "rev-parse", "lane/a"
    )

    moved = fixture.root / "moved checkout"
    if kind == "linked":
        _ = output(repository, "worktree", "move", str(nested), str(moved))
    else:
        _ = nested.rename(moved)
    retired, report = fixture.run_land("nested", ("lane/a",), github)
    assert retired == 0, report
    assert not lane.exists()
    assert (moved / "notes.txt").read_text("utf-8") == "uncommitted\n"


def test_landing_keeps_checkout_held_by_gate(fixture: Fixture) -> None:
    lane = fixture.lane("lane/a", "main", "a.txt")
    gate = Path(output(lane, "rev-parse", "--absolute-git-dir")) / "gate.pid"
    github = FakeGitHub(fixture.repo)
    with gate.open("a+b") as held:
        flock(held, LOCK_EX)
        code, out = fixture.run_land("held", ("lane/a",), github)
        assert code == 0, out
        assert f"kept {lane}: a gate holds its lock" in out
        assert lane.is_dir()

    retired, report = fixture.run_land("held", ("lane/a",), github)
    assert retired == 0, report
    assert not lane.exists()


def test_landing_keeps_git_locked_worktree_and_build(fixture: Fixture) -> None:
    lane = fixture.lane("lane/a", "main", "a.txt")
    _ = (fixture.repo / ".git/info/exclude").write_text(
        "/target\n", encoding="utf-8"
    )
    artifact = lane / "target/build"
    artifact.parent.mkdir()
    _ = artifact.write_text("build\n", encoding="utf-8")
    _ = output(fixture.repo, "worktree", "lock", str(lane))
    github = FakeGitHub(fixture.repo)
    dry_status, planned = fixture.run_land(
        "locked", ("lane/a",), github, Options(dry_run=True)
    )
    code, out = fixture.run_land("locked", ("lane/a",), github)
    assert (dry_status, code) == (0, 0), planned + out
    reason = f"kept {lane}: Git has locked the worktree"
    assert reason in planned
    assert reason in out
    assert artifact.read_text("utf-8") == "build\n"
    assert output(fixture.repo, "rev-parse", "lane/a") == output(
        fixture.origin, "rev-parse", "lane/a"
    )


@pytest.mark.parametrize("change", FrozenList(("head", "branch")))
def test_cleanup_keeps_a_worktree_whose_checkout_changed(
    fixture: Fixture,
    change: Literal["head", "branch"],
) -> None:
    lane = fixture.lane("lane/a", "main", "a.txt")
    local = output(lane, "rev-parse", "HEAD")
    if change == "head":
        _ = commit(lane, "b.txt")
    else:
        _ = output(lane, "switch", "-q", "--detach")
    current = output(lane, "rev-parse", "HEAD")

    assert not remove_local(
        fixture.repo, branch="lane/a", path=lane, local=local, dry_run=False
    )
    assert (
        f"kept {lane}: its {change} changed" in fixture.capsys.readouterr().out
    )
    assert output(lane, "rev-parse", "HEAD") == current


def test_the_checks_notes_are_pushed_before_the_pr_opens(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    github = FakeGitHub(fixture.repo)
    code, out = fixture.run_land("noted", ("lane/a",), github)
    assert code == 0, out
    assert github.noted_before_pr == (True,)
    assert f"CHECKED {fixture.main_tip()[:9]} land/noted" in out


def test_failed_note_publication_stops_before_pushing_landing_branch(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    github = FakeGitHub(fixture.repo)
    code, out = fixture.run_land(
        "unpushed",
        ("lane/a",),
        github,
        Options(checks=FrozenList((RECORD, FAIL))),
    )
    assert code == 1, out
    assert "failed with status 3; no landing branch was pushed" in out
    assert not output(fixture.origin, "ls-remote", ".", "land/unpushed")
    assert not github.noted_before_pr


def test_a_dry_run_pushes_no_notes(fixture: Fixture) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    github = FakeGitHub(fixture.repo)
    code, out = fixture.run_land(
        "dry", ("lane/a",), github, Options(dry_run=True)
    )
    assert code == 0, out
    assert "would push land/dry" in out
    assert not output(
        fixture.origin, "ls-remote", ".", "refs/notes/librarian-outcomes"
    )


@pytest.mark.parametrize("dry_run", FrozenList((False, True)))
def test_landing_uses_the_same_required_checks_as_ci(
    tmp_path: Path,
    *,
    dry_run: bool,
) -> None:
    full = tmp_path / "standards"
    proof = proving(str(full), "origin/main", dry_run=dry_run)
    assert FrozenList(FrozenList(command) for command in proof.commands) == (
        (
            "uv",
            "run",
            "--locked",
            "--project",
            "tools",
            "prereview",
            "origin/main",
        ),
        (
            "uv",
            "run",
            "--locked",
            "--project",
            "tools",
            "ci-steps",
            "required",
            str(full),
        ),
        (
            "uv",
            "run",
            "--locked",
            "--project",
            "tools",
            "ci-steps",
            "checks",
            str(full),
            *(("--isolated",) if dry_run else ()),
        ),
    )
