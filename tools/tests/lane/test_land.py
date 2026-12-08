import json
import os
import sys
from dataclasses import dataclass
lazy from collections.abc import Sequence
lazy from pathlib import Path

import pytest
from ordered.types import FrozenList, FrozenOrderedDict

from sm_tools.lane.core.land import (
    PR_TRIES,
    LandingError,
    RunListingError,
    WorkflowRun,
)
from sm_tools.lane.shell import land as lane_land
from sm_tools.lane.shell.github import ci_run
from sm_tools.lane.shell.land import Landing, output, pick, push_notes
from sm_tools.repository.core.notes import (
    NOTES,
    NOTES_BACKOFF_SECONDS,
    NOTES_TRIES,
)

RECORDING = FrozenList((
    FrozenList(("git", "notes", "--ref=checks", "add", "-f", "-m", "a pass")),
))
FAILING = FrozenList((
    FrozenList((sys.executable, "-c", "raise SystemExit(3)")),
))
ENVIRONMENT = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "fixture",
    "GIT_AUTHOR_EMAIL": "fixture@invalid",
    "GIT_COMMITTER_NAME": "fixture",
    "GIT_COMMITTER_EMAIL": "fixture@invalid",
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
})
STALE_HEAD = "0" * 40
SHRINKS = "engine change -2 since 0123456789\n"
GROWS = "engine change +2 since 0123456789\n"
START = "2efa8c8c6"
DESCRIPTION = (
    f"Shared mechanisms.\n\nEngine at start: {START} (60282 lines). Closes only"
    " below that (MODEL §1 decision 38).\n"
)


class FakeGitHub:
    def __init__(
        self,
        repo: Path,
        *,
        creates_after: int = 0,
        state: str = "success",
        stale: int = 0,
        failures: int = 0,
    ) -> None:
        self.repo: Path = repo
        self.creates_after: int = creates_after
        self.state: str = state
        self.stale: int = stale
        self.failures: int = failures
        self.description: str = DESCRIPTION
        self.milestones: list[int] = []
        self.listing: str | None = None
        self.jobs_payload: str | None = None
        self.job_requests: list[tuple[int, int]] = []
        self.prs: dict[str, int] = {}
        self.comments: list[int] = []
        self.noted_before_pr: list[bool] = []

    def open_pr(self, branch: str) -> int | None:
        return self.prs.get(branch)

    def create_pr(self, branch: str, title: str, body_file: Path) -> None:
        assert title
        assert body_file.name
        notes = output(self.repo, "ls-remote", "origin", "refs/notes/checks")
        self.noted_before_pr.append(bool(notes))
        if self.creates_after:
            self.creates_after -= 1
            return
        self.prs |= {branch: len(self.prs) + 1}

    def pr_head(self, pr: int) -> str:
        if self.failures:
            self.failures -= 1
            message = "gh pr view: connection reset"
            raise LandingError(message)
        if self.stale:
            self.stale -= 1
            return STALE_HEAD
        branch = next(b for b, n in self.prs.items() if n == pr)
        return output(self.repo, "rev-parse", f"origin/{branch}")

    def ci(self, branch: str, head: str) -> WorkflowRun | None:
        if self.listing is not None:
            return ci_run(self.listing, head)
        pushed = output(self.repo, "rev-parse", f"origin/{branch}")
        return (
            WorkflowRun(head, "completed", self.state, "pull_request")
            if pushed == head and self.state != "pending"
            else None
        )

    def jobs(self, run_id: int, attempt: int) -> str:
        self.job_requests.append((run_id, attempt))
        if self.jobs_payload is None:
            message = "Actions jobs unavailable"
            raise LandingError(message)
        return self.jobs_payload

    def milestone(self, number: int) -> str:
        self.milestones.append(number)
        return self.description

    def comment(self, pr: int, body: str) -> None:
        assert body
        self.comments.append(pr)

    def github(self) -> lane_land.GitHub:
        return lane_land.GitHub(
            self.open_pr,
            self.create_pr,
            self.pr_head,
            self.ci,
            self.comment,
            self.jobs,
            self.milestone,
        )


@dataclass(frozen=True, slots=True)
class Options:
    after: str | None = None
    dry_run: bool = False
    checks: Sequence[Sequence[str]] = RECORDING
    volume: str = SHRINKS
    running: str = SHRINKS
    body: str = "The body.\n\nMilestone: 5\n"


def commit(path: Path, name: str) -> str:
    _ = (path / name).write_text(name + "\n", encoding="utf-8")
    _ = output(path, "add", name)
    _ = output(path, "commit", "-q", "-m", name)
    return output(path, "rev-parse", "HEAD")


@dataclass(frozen=True, slots=True)
class Fixture:
    root: Path
    origin: Path
    repo: Path
    capsys: pytest.CaptureFixture[str]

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
        lanes: Sequence[str],
        github: FakeGitHub,
        options: Options | None = None,
    ) -> tuple[int, str]:
        chosen = options or Options()
        title = None if chosen.dry_run else "Title"
        _ = (self.root / "body.md").write_text(chosen.body, encoding="utf-8")
        landing = Landing(
            self.repo,
            name,
            FrozenList(lanes),
            chosen.after,
            title,
            self.root / "body.md",
        )
        try:
            lane_land.land(
                landing,
                github.github(),
                lambda _worktree, _base: chosen.checks,
                lambda: None,
                lambda _worktree, revision: (
                    chosen.running if revision == START else chosen.volume
                ),
            )
        except LandingError as error:
            return error.code, f"{self.capsys.readouterr().out}{error}\n"
        return 0, self.capsys.readouterr().out

    def main_tip(self) -> str:
        return output(self.origin, "rev-parse", "main")


@pytest.fixture
def fixture(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> Fixture:
    monkeypatch.setenv("TEMP", str(tmp_path))
    monkeypatch.setenv("SM_SEED_DIR", str(tmp_path / "no-seed"))
    monkeypatch.setenv("SM_LANE_RESERVE_GB", "0")
    monkeypatch.setenv("SM_LANE_BUILD_GB", "0")
    for name, value in ENVIRONMENT.items():
        monkeypatch.setenv(name, value)
    origin = tmp_path / "origin.git"
    repo = tmp_path / "repo"
    _ = output(tmp_path, "init", "-q", "--bare", "-b", "main", str(origin))
    _ = output(tmp_path, "init", "-q", "-b", "main", str(repo))
    made = Fixture(tmp_path, origin, repo, capsys)
    _ = commit(repo, "base.txt")
    _ = output(repo, "remote", "add", "origin", str(origin))
    _ = output(repo, "push", "-q", "-u", "origin", "main")
    _ = output(repo, "fetch", "-q", "origin")
    return made


def runs(*rows: tuple[str, str, str, str, int, int]) -> str:
    keys = ("headSha", "status", "conclusion", "event", "databaseId", "attempt")
    return json.dumps([dict(zip(keys, row, strict=True)) for row in rows])


def test_lands_lanes_and_removes_only_landed_ones(fixture: Fixture) -> None:
    first = fixture.lane("lane/a", "main", "a1.txt", "a2.txt")
    stacked = fixture.lane("lane/b", "lane/a", "b.txt")
    dirty = fixture.lane("lane/c", "main", "c.txt")
    _ = (dirty / "notes.txt").write_text("unsaved\n", encoding="utf-8")
    moved = fixture.lane("lane/d", "main", "d.txt")
    github = FakeGitHub(fixture.repo)
    _ = commit(moved, "unpushed.txt")
    code, out = fixture.run_land(
        "batch", ("lane/a", "lane/b", "lane/c", "lane/d"), github
    )
    assert code == 0, out
    landed = output(fixture.origin, "log", "--format=%s", "main").split()
    assert landed == ["d.txt", "c.txt", "b.txt", "a2.txt", "a1.txt", "base.txt"]
    assert github.comments == [1]
    assert not (first.exists())
    assert not (stacked.exists())
    assert dirty.exists()
    assert moved.exists()
    assert f"kept {dirty}: it has uncommitted changes" in out
    assert "kept lane/d" in out
    branches = output(
        fixture.repo,
        "for-each-ref",
        "--format=%(refname)",
        "refs/heads",
        "refs/remotes",
    )
    assert sorted(
        ref for ref in branches.split() if not ref.endswith("/HEAD")
    ) == [
        "refs/heads/lane/c",
        "refs/heads/lane/d",
        "refs/heads/main",
        "refs/remotes/origin/lane/c",
        "refs/remotes/origin/main",
    ]


def test_a_conflict_stops_and_a_rerun_continues_after_its_resolution(
    fixture: Fixture,
) -> None:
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
    github = FakeGitHub(fixture.repo)
    code, out = fixture.run_land("conflict", ("lane/one", "lane/two"), github)
    assert code == 2, out
    assert "same.txt" in out
    worktree = fixture.root / "collab" / "land-conflict"
    _ = (worktree / "same.txt").write_text("both\n", encoding="utf-8")
    _ = output(worktree, "add", "same.txt")
    _ = output(worktree, "-c", "core.editor=true", "cherry-pick", "--continue")
    code, out = fixture.run_land("conflict", ("lane/one", "lane/two"), github)
    assert code == 0, out
    subjects = output(fixture.origin, "log", "--format=%s", "main").splitlines()
    assert subjects == [
        "after.txt",
        "two adds",
        "one edits",
        "same.txt",
        "base.txt",
    ]
    assert "kept lane/two" in out


def test_a_failed_check_names_its_status_and_pushes_nothing(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "crash", ("lane/a",), FakeGitHub(fixture.repo), Options(checks=FAILING)
    )
    assert code == 1, out
    assert "failed with status 3; nothing was pushed" in out
    refs = output(fixture.origin, "for-each-ref", "--format=%(refname)")
    assert "refs/heads/land/crash" not in refs.split()


def test_retries_the_pr_and_refuses_when_none_opens(fixture: Fixture) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "late", ("lane/a",), FakeGitHub(fixture.repo, creates_after=2)
    )
    assert code == 0, out
    before = fixture.main_tip()
    _ = fixture.lane("lane/b", "main", "b.txt")
    code, out = fixture.run_land(
        "never", ("lane/b",), FakeGitHub(fixture.repo, creates_after=PR_TRIES)
    )
    assert code == 1, out
    assert "no PR" in out
    assert fixture.main_tip() == before


def test_a_red_run_or_a_moved_main_lands_nothing(fixture: Fixture) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    before = fixture.main_tip()
    code, out = fixture.run_land(
        "red", ("lane/a",), FakeGitHub(fixture.repo, state="failure")
    )
    assert (code, fixture.main_tip()) == (4, before), out
    _ = fixture.lane("lane/b", "main", "b.txt")
    github = FakeGitHub(fixture.repo)
    _ = output(fixture.repo, "fetch", "-q", "origin")
    pick(Landing(fixture.repo, "moved", FrozenList(("lane/b",)), None))
    moved = fixture.lane("lane/other", "main", "other.txt")
    _ = output(moved, "push", "-q", "origin", "HEAD:main")
    code, out = fixture.run_land("moved", ("lane/b",), github)
    assert code == 3, out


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
    code, out = fixture.run_land(
        "stacked", ("lane/b",), FakeGitHub(fixture.repo), Options(after=earlier)
    )
    assert code == 0, out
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


def test_a_landing_prints_its_milestone_running_total(fixture: Fixture) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    github = FakeGitHub(fixture.repo)
    code, out = fixture.run_land(
        "budget", ("lane/a",), github, Options(volume=GROWS)
    )
    assert code == 0, out
    assert github.milestones == [5]
    assert (
        f"milestone 5: engine 60282 → 60280 since {START}, running -2;"
        " this landing +2"
    ) in out


def test_a_growing_landing_over_its_milestone_start_is_refused_before_the_proof(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    before = output(fixture.origin, "for-each-ref")
    code, out = fixture.run_land(
        "over",
        ("lane/a",),
        FakeGitHub(fixture.repo),
        Options(volume=GROWS, running=GROWS, checks=FAILING),
    )
    assert code == 1, out
    assert "running +2; this landing +2" in out
    assert "milestone 5 runs +2 lines over its start" in out
    assert "grows the engine by +2" in out
    assert "failed with status" not in out
    assert output(fixture.origin, "for-each-ref") == before


def test_a_shrinking_landing_lands_while_its_milestone_is_over(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "down", ("lane/a",), FakeGitHub(fixture.repo), Options(running=GROWS)
    )
    assert code == 0, out
    assert "running +2; this landing -2" in out


@pytest.mark.parametrize(
    "body",
    ["No milestone.\n", "Milestone: five\n", "Milestone: 5\nMilestone: 4\n"],
)
def test_a_body_without_one_milestone_line_is_refused(
    fixture: Fixture, body: str
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "nameless", ("lane/a",), FakeGitHub(fixture.repo), Options(body=body)
    )
    assert code == 1, out
    assert "the body needs one line 'Milestone: N'" in out


def test_milestone_none_lands_only_an_unchanged_engine(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    github = FakeGitHub(fixture.repo)
    unchanged = "engine change +0 since 0123456789\n"
    none = "Milestone: none\n"
    code, out = fixture.run_land(
        "docs", ("lane/a",), github, Options(volume=GROWS, body=none)
    )
    assert code == 1, out
    assert "the engine changes by +2 lines under 'Milestone: none'" in out
    code, out = fixture.run_land(
        "docs", ("lane/a",), github, Options(volume=unchanged, body=none)
    )
    assert code == 0, out
    assert github.milestones == []


def test_a_milestone_without_its_start_line_is_refused(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    github = FakeGitHub(fixture.repo)
    github.description = "No budget yet.\n"
    code, out = fixture.run_land("startless", ("lane/a",), github)
    assert code == 1, out
    assert (
        "milestone 5's description has no start line; add 'Engine at start: "
        in out
    )


def test_a_dry_run_prints_the_budget_and_its_refusal(fixture: Fixture) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "dry",
        ("lane/a",),
        FakeGitHub(fixture.repo),
        Options(dry_run=True, volume=GROWS, running=GROWS),
    )
    assert code == 0, out
    assert "running +2; this landing +2" in out
    assert "dry run: milestone 5 runs +2 lines over its start" in out


def test_a_volume_without_its_change_line_stops_the_landing(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    code, out = fixture.run_land(
        "blind",
        ("lane/a",),
        FakeGitHub(fixture.repo),
        Options(volume="no total\n"),
    )
    assert code == 1, out
    assert "volume named no engine change" in out


def test_ci_run_reads_only_the_pull_request_run_on_the_head() -> None:
    assert ci_run(runs(), "h") is None
    listing = runs(
        ("old", "completed", "success", "pull_request", 10, 1),
        ("h", "completed", "success", "push", 11, 1),
        ("h", "in_progress", "", "pull_request", 12, 2),
        ("h", "completed", "success", "pull_request", 9, 1),
    )
    assert ci_run(listing, "h") == WorkflowRun(
        "h", "in_progress", "", "pull_request", 12, 2
    )


def test_landing_reports_queues_for_the_verified_run(fixture: Fixture) -> None:
    lane = fixture.lane("lane/a", "main", "a.txt")
    head = output(lane, "rev-parse", "HEAD")
    github = FakeGitHub(fixture.repo)
    github.listing = runs(
        (head, "completed", "success", "push", 11, 1),
        (head, "completed", "success", "pull_request", 12, 2),
        (head, "completed", "success", "pull_request", 9, 1),
    )
    github.jobs_payload = """[
        {"jobs": [
            {"name": "checks", "conclusion": "success",
             "created_at": "2026-11-30T14:54:50Z", "started_at": "2026-11-30T14:54:52Z",
             "completed_at": "2026-11-30T14:55:28Z"},
            {"name": "target", "conclusion": "skipped",
             "created_at": "2026-11-30T14:54:50Z", "started_at": "2026-11-30T14:54:50Z",
             "completed_at": "2026-11-30T14:54:50Z"}
        ]},
        {"jobs": [
            {"name": "more-checks", "conclusion": "success",
             "created_at": "2026-11-30T14:54:55Z", "started_at": "2026-11-30T14:54:59Z",
             "completed_at": "2026-11-30T14:55:15Z"},
            {"name": "cancelled", "conclusion": "cancelled", "started_at": null}
        ]}
    ]"""
    code, out = fixture.run_land("timed", ("lane/a",), github)
    assert (code, fixture.main_tip()) == (0, head), out
    assert github.job_requests == [(12, 2)]
    assert (
        "#1 run 12: 2 timed jobs, queue max 4s (more-checks), total wall 38s"
        in out
    )
    assert "Job queues: checks 2s, more-checks 4s" in out


@pytest.mark.parametrize(
    "payload", [None, "garbled", '[{"jobs":[{"conclusion":"skipped"}]}]']
)
def test_unavailable_job_timings_leave_landing_verification_intact(
    fixture: Fixture, payload: str | None
) -> None:
    lane = fixture.lane("lane/a", "main", "a.txt")
    head = output(lane, "rev-parse", "HEAD")
    github = FakeGitHub(fixture.repo)
    github.listing = runs((head, "completed", "success", "pull_request", 12, 2))
    github.jobs_payload = payload
    code, out = fixture.run_land("untimed", ("lane/a",), github)
    assert (code, fixture.main_tip()) == (0, head), out
    assert github.job_requests == [(12, 2)]
    assert "#1 run 12: job queue times unavailable" in out


@pytest.mark.parametrize(
    "listing",
    [
        "<html>rate limited</html>",
        '{"runs": []}',
        '[{"headSha": "h"}]',
        '[{"headSha": "h", "status": null, "conclusion": "", "event": "push"}]',
    ],
)
def test_malformed_run_listings_are_refused(listing: str) -> None:
    with pytest.raises(RunListingError):
        _ = ci_run(listing, "h")


def test_a_malformed_run_listing_stops_the_wait_at_once(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    before = fixture.main_tip()
    github = FakeGitHub(fixture.repo)
    github.listing = "garbled"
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
        "slow", ("lane/a",), FakeGitHub(fixture.repo, stale=2, failures=2)
    )
    assert code == 0, out
    assert "waits for GitHub to show" in out
    assert "is not ready: gh pr view: connection reset" in out
    assert output(fixture.origin, "log", "-1", "--format=%s", "main") == "a.txt"


def interrupted(landing: Landing, target: str, *, dry_run: bool) -> None:
    message = f"interrupted {landing.name} at {target} dry={dry_run}"
    raise LandingError(message)


def test_a_rerun_after_landing_goes_straight_to_cleanup(
    fixture: Fixture, monkeypatch: pytest.MonkeyPatch
) -> None:
    path = fixture.lane("lane/a", "main", "a.txt")
    with monkeypatch.context() as patched:
        patched.setattr(lane_land, "clean", interrupted)
        code, out = fixture.run_land(
            "again", ("lane/a",), FakeGitHub(fixture.repo)
        )
    assert code == 1, out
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


def test_the_checks_notes_are_pushed_before_the_pr_opens(
    fixture: Fixture,
) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    github = FakeGitHub(fixture.repo)
    code, out = fixture.run_land("noted", ("lane/a",), github)
    assert code == 0, out
    assert github.noted_before_pr == [True]
    assert f"CHECKED {fixture.main_tip()[:9]} land/noted" in out


def test_a_dry_run_pushes_no_notes(fixture: Fixture) -> None:
    _ = fixture.lane("lane/a", "main", "a.txt")
    github = FakeGitHub(fixture.repo)
    code, out = fixture.run_land(
        "dry", ("lane/a",), github, Options(dry_run=True)
    )
    assert code == 0, out
    assert "would push refs/notes/checks" in out
    assert not output(fixture.origin, "ls-remote", ".", "refs/notes/checks")


def note(clone: Path, message: str) -> None:
    _ = output(clone, "notes", f"--ref={NOTES}", "add", "-f", "-m", message)


@dataclass(frozen=True, slots=True)
class Racers:
    origin: Path
    ours: Path
    theirs: Path

    def on_origin(self) -> str:
        return output(self.origin, "notes", f"--ref={NOTES}", "show", "main")


@pytest.fixture
def racers(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Racers:
    for name, value in ENVIRONMENT.items():
        monkeypatch.setenv(name, value)
    origin = tmp_path / "origin.git"
    _ = output(tmp_path, "init", "-q", "--bare", "-b", "main", str(origin))
    seeded = tmp_path / "seeded"
    _ = output(tmp_path, "init", "-q", "-b", "main", str(seeded))
    _ = commit(seeded, "base.txt")
    _ = output(seeded, "push", "-q", str(origin), "main")
    clones = (tmp_path / "ours", tmp_path / "theirs")
    for clone in clones:
        _ = output(tmp_path, "clone", "-q", str(origin), str(clone))
    return Racers(origin, *clones)


def test_a_notes_push_that_loses_a_race_merges_and_keeps_both(
    racers: Racers,
) -> None:
    note(racers.theirs, "rust lint .")
    note(racers.ours, "python lint tools")
    _ = output(racers.theirs, "push", "-q", "origin", NOTES)
    pauses: list[float] = []
    push_notes(racers.ours, pauses.append)
    assert racers.on_origin().splitlines() == [
        "python lint tools",
        "rust lint .",
    ]
    assert pauses == [NOTES_BACKOFF_SECONDS]


def test_a_notes_push_origin_keeps_rejecting_fails_by_name(
    racers: Racers,
) -> None:
    note(racers.theirs, "rust lint .")
    _ = output(racers.theirs, "push", "-q", "origin", NOTES)
    hook = racers.origin / "hooks" / "pre-receive"
    _ = hook.write_text("#!/bin/sh\necho busy >&2\nexit 1\n", encoding="utf-8")
    hook.chmod(0o755)
    note(racers.ours, "python lint tools")
    pauses: list[float] = []
    with pytest.raises(
        LandingError, match=f"rejected {NOTES} {NOTES_TRIES} times"
    ):
        push_notes(racers.ours, pauses.append)
    assert len(pauses) == NOTES_TRIES - 1
    assert pauses == sorted(pauses)


def test_landing_proves_then_verifies_each_gate_from_the_pinned_standards(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    full = tmp_path / "standards"
    (full / "checks").mkdir(parents=True)
    _ = (full / "checks/pyproject.toml").write_text("")
    monkeypatch.setenv("STANDARDS", str(full))

    match lane_land.checks_in(tmp_path, "origin/main"):
        case [rust, python, _, rust_verify, python_verify]:
            pass
        case checks:
            pytest.fail(f"unexpected checks: {checks}")
    gate = (
        "uv",
        "run",
        "--frozen",
        "-q",
        "--project",
        f"{full}/checks",
        "python",
        "-I",
        "-m",
        "checks",
        "gate",
    )
    rust_tail = (
        "--checks=format,lint,test,workflows,doc-links",
        "--duplication-base=origin/main",
        ".",
    )
    assert tuple(rust) == (*gate, "rust", "step", *rust_tail)
    assert tuple(python) == (*gate, "python", "step", "tools")
    assert tuple(rust_verify) == (*gate, "rust", "step", "--verify", *rust_tail)
    assert tuple(python_verify) == (
        *gate,
        "python",
        "step",
        "--verify",
        "tools",
    )
