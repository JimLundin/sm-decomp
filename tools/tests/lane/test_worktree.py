import fcntl
import json
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from queue import Queue
from typing import BinaryIO
lazy from collections.abc import Mapping
lazy from pathlib import Path

import pytest
from checks.git import git
from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.lane.core.worktree import ADD_LOCK, GB, BuildUsage, Checkout
from sm_tools.lane.shell import worktree
from sm_tools.lane.shell.worktree import run

IDENTITY = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "worktree-check",
    "GIT_AUTHOR_EMAIL": "worktree-check@localhost",
    "GIT_COMMITTER_NAME": "worktree-check",
    "GIT_COMMITTER_EMAIL": "worktree-check@localhost",
})
LOCKS = FrozenList((".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"))
DEP_INFO = FrozenList(("deps/x.d", ".fingerprint/x-1/dep-lib-x"))
FAKE_GH = f"""#!{sys.executable}
import os
import sys
import time

args = sys.argv[1:]
with open(os.environ["FAKE_GH_LOG"], "a", encoding="utf-8") as log:
    log.write(" ".join(args) + "\\n")
called = " ".join(args[:2])
if called == os.environ.get("FAKE_GH_HANG"):
    time.sleep(30)
if called == os.environ.get("FAKE_GH_FAIL"):
    print("HTTP 401: Bad credentials", file=sys.stderr)
    sys.exit(1)
if called == "api --paginate":
    issue = args[-1].split("/")[4]
    print(os.environ.get(f"FAKE_GH_BLOCKED_BY_{{issue}}", "[[]]"))
if called == "project item-list":
    print(os.environ.get("FAKE_GH_ITEM", "PVTI_item"))
"""
BLOCKED_BY = (
    "api --paginate --slurp repos/{{owner}}/{{repo}}/issues/{}/dependencies/blocked_by"
    "?per_page=100"
)
FADE_NUMBER = 99001
FADE_URL = f"https://github.com/JimLundin/sm-decomp/issues/{FADE_NUMBER}"
ASSIGN = "issue edit {} --add-assignee @me"
SET_STATUS = (
    "project item-edit --project-id PVT_kwHOBXamYs4BtuOi --id PVTI_item"
    " --field-id PVTSSF_lAHOBXamYs4BtuOizhr2SXA"
    " --single-select-option-id c447b4f3"
)
NO_ISSUE = FrozenList(("--no-issue",))
SOURCES = FrozenOrderedDict({
    ".gitignore": "target/",
    "same.rs": "same",
    "changed.rs": "old",
    "deleted.rs": "gone",
})


@dataclass(frozen=True, slots=True)
class Fixture:
    tmp: Path
    repo: Path
    seed: Path
    monkeypatch: pytest.MonkeyPatch
    capsys: pytest.CaptureFixture[str]

    @property
    def built(self) -> Path:
        return self.seed / "target/debug"

    @property
    def gh_calls(self) -> FrozenList[str]:
        log = self.tmp / "gh.log"
        text = log.read_text("utf-8") if log.exists() else ""
        return FrozenList(text.splitlines())

    def git(self, *arguments: str, cwd: Path | None = None) -> str:
        done = git(str(cwd or self.repo), *arguments)
        done.check_returncode()
        return done.stdout.strip()

    def add(
        self,
        lane: str,
        base: str,
        environment: Mapping[str, str],
        flags: FrozenList[str] = NO_ISSUE,
    ) -> str:
        for name, value in environment.items():
            self.monkeypatch.setenv(name, value)
        status = run(("add", lane, str(self.tmp / lane), base, *flags))
        captured = self.capsys.readouterr()
        assert status == 0, captured.out + captured.err
        return captured.out + captured.err


def linked(a: Path, b: Path) -> bool:
    return a.stat().st_ino == b.stat().st_ino


def newer(a: Path, b: Path) -> bool:
    return a.stat().st_mtime_ns > b.stat().st_mtime_ns


def build_seed(seed: Path) -> None:
    built = seed / "target/debug"
    (built / "deps").mkdir(parents=True)
    (built / ".fingerprint/x-1").mkdir(parents=True)
    (seed / "target/release").mkdir()
    _ = (built / "deps/x.rlib").write_text("built\n")
    for info in DEP_INFO:
        _ = (built / info).write_text("info\n")
    _ = (seed / "target/release/out").write_text("shipped\n")
    for lock in LOCKS:
        (built / lock).touch()


@pytest.fixture
def fixture(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> Fixture:
    repo = tmp_path / "repo"
    repo.mkdir()
    seed = tmp_path / "seed"
    for name, value in IDENTITY.items():
        monkeypatch.setenv(name, value)
    monkeypatch.setenv("SM_SEED_DIR", str(seed))
    monkeypatch.setenv("SM_LANE_RESERVE_GB", "0")
    monkeypatch.setenv("SM_LANE_BUILD_GB", "0")
    standards = tmp_path / "standards"
    for language in ("rust", "python"):
        (standards / language).mkdir(parents=True)
        _ = (standards / language / "check.sh").write_text("")
    monkeypatch.setenv("STANDARDS", str(standards))
    monkeypatch.setenv("STANDARDS_AUDIT", str(standards))
    fake_gh = tmp_path / "bin/gh"
    fake_gh.parent.mkdir()
    _ = fake_gh.write_text(FAKE_GH, "utf-8")
    fake_gh.chmod(0o755)
    monkeypatch.setenv("PATH", str(fake_gh.parent), prepend=os.pathsep)
    monkeypatch.setenv("FAKE_GH_LOG", str(tmp_path / "gh.log"))
    monkeypatch.chdir(repo)
    made = Fixture(tmp_path, repo, seed, monkeypatch, capsys)
    _ = made.git("init", "-q", "-b", "main", ".")
    _ = made.git("config", "commit.gpgsign", "false")
    for name, text in SOURCES.items():
        _ = (repo / name).write_text(text + "\n")
    _ = made.git("add", "-A")
    _ = made.git("commit", "-q", "-m", "seed")
    _ = made.git("worktree", "add", "-q", "--detach", str(seed), "HEAD")
    build_seed(seed)
    _ = (repo / "changed.rs").write_text("new\n")
    _ = made.git("rm", "-q", "deleted.rs")
    _ = (repo / "added.rs").write_text("added\n")
    _ = made.git("add", "-A")
    _ = made.git("commit", "-q", "-m", "base")
    return made


def check_lane(
    fixture: Fixture, lane: str, environment: Mapping[str, str]
) -> None:
    (fixture.seed / "target/.seeded").touch()
    assert f"{lane} the build" in fixture.add(lane, "main", environment)
    path = fixture.tmp / lane
    built = path / "target/debug"
    seed = fixture.built
    assert fixture.git("rev-parse", "HEAD", cwd=path) == fixture.git(
        "rev-parse", "main"
    )
    assert (built / "deps/x.rlib").read_text() == "built\n"
    assert not (path / "target/release").exists()
    assert linked(built / "deps/x.rlib", seed / "deps/x.rlib") == (
        lane == "linked"
    )
    for lock in LOCKS:
        assert (seed / lock).is_file(), f"the seed's {lock} is missing"
        (built / lock).touch()
        assert not linked(built / lock, seed / lock), f"{lock} is shared"
    for info in DEP_INFO:
        assert (built / info).read_text() == "info\n"
        assert not linked(built / info, seed / info), f"{info} is shared"
        _ = (built / info).write_text("rewritten\n")
        assert (seed / info).read_text() == "info\n"
    rlib = built / "deps/x.rlib"
    assert newer(path / "changed.rs", rlib), "a changed source looks built"
    assert newer(path / "added.rs", rlib), "an added source looks built"
    assert not newer(path / "same.rs", rlib), (
        "an unchanged source looks changed"
    )
    assert not fixture.git("status", "--porcelain", cwd=path)


def test_an_unbuilt_seed_starts_cold(fixture: Fixture) -> None:
    assert "first build is cold" in fixture.add("cold", "HEAD", {})
    assert not (fixture.tmp / "cold/target").exists()


def test_a_lane_links_the_seed_build(fixture: Fixture) -> None:
    check_lane(fixture, "linked", {})


def test_sm_seed_copy_copies_the_seed_build(fixture: Fixture) -> None:
    check_lane(fixture, "copied", {"SM_SEED_COPY": "1"})


def test_a_changed_build_configuration_rebuilds_everything(
    fixture: Fixture,
) -> None:
    (fixture.seed / "target/.seeded").touch()
    _ = (fixture.repo / "Cargo.toml").write_text("[workspace]\n")
    _ = fixture.git("add", "Cargo.toml")
    _ = fixture.git("commit", "-q", "-m", "configure")
    out = fixture.add("configured", "main", {})
    assert "Cargo.toml changed since" in out
    path = fixture.tmp / "configured"
    rlib = path / "target/debug/deps/x.rlib"
    assert newer(path / "same.rs", rlib), "an unchanged source looks built"


def lane_with_target(fixture: Fixture, lane: str, base: str = "main") -> Path:
    _ = fixture.add(lane, base, {})
    path = fixture.tmp / lane
    (path / "target/debug").mkdir(parents=True)
    _ = (path / "target/debug/out").write_text("x" * 2048)
    return path


def commit(fixture: Fixture, path: Path, name: str) -> None:
    _ = (path / name).write_text(f"{name}\n")
    _ = fixture.git("add", name, cwd=path)
    _ = fixture.git("commit", "-q", "-m", name, cwd=path)


def landed_lane(fixture: Fixture, lane: str) -> Path:
    path = lane_with_target(fixture, lane)
    commit(fixture, path, f"{lane}.rs")
    _ = fixture.git("update-ref", "refs/remotes/origin/main", lane)
    return path


def refused(fixture: Fixture, lane: str) -> str:
    status = run(("add", lane, str(fixture.tmp / lane), "main", "--issue", "7"))
    captured = fixture.capsys.readouterr()
    assert status == 3, captured.out + captured.err
    return captured.err


def test_add_refuses_a_lane_past_the_most_worktrees_with_a_build(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    fixture.monkeypatch.setenv("SM_LANE_MAX", "1")
    message = refused(fixture, "second")
    assert "1 worktrees already hold a target/, the most is 1" in message
    assert f"worktree prune frees the builds of {landed}" in message
    assert not (fixture.tmp / "second").exists()
    assert not fixture.gh_calls, "a refused lane claimed its issue"


def test_concurrent_adds_share_the_final_build_slot(fixture: Fixture) -> None:
    (fixture.seed / "target/.seeded").touch()
    fixture.monkeypatch.setenv("SM_LANE_MAX", "1")
    arrived: Queue[None] = Queue()
    start: Queue[None] = Queue()
    flock = fcntl.flock

    def race_for_slot(file: BinaryIO, flags: int) -> None:
        if Path(file.name).name == ADD_LOCK:
            arrived.put(None)
            start.get(timeout=10)
        flock(file, flags)

    def add(lane: str) -> int:
        repo = fixture.repo if lane == "first" else fixture.seed
        return worktree.add(
            lane, fixture.tmp / lane, "main", fixture.seed, repo
        )

    fixture.monkeypatch.setattr(fcntl, "flock", race_for_slot)
    branches = ("first", "second")
    with ThreadPoolExecutor(max_workers=2) as workers:
        results = workers.map(add, branches)
        for _ in branches:
            arrived.get(timeout=10)
        for _ in branches:
            start.put(None)
        assert sorted(results) == [0, 3]
    assert (
        sum((fixture.tmp / lane / "target").is_dir() for lane in branches) == 1
    )


def test_add_refuses_even_if_a_prune_candidate_cannot_be_inspected(
    fixture: Fixture,
) -> None:
    _ = landed_lane(fixture, "landed")
    fixture.monkeypatch.setenv("SM_LANE_MAX", "1")

    def unavailable(
        _checkout: Checkout, _repo: Path, *, lane: bool
    ) -> BuildUsage:
        assert lane
        raise PermissionError

    fixture.monkeypatch.setattr(worktree, "build_usage", unavailable)
    _ = refused(fixture, "second")
    assert not (fixture.tmp / "second").exists()


def test_add_refuses_a_lane_the_disk_has_no_room_for(fixture: Fixture) -> None:
    for variable in ("SM_LANE_RESERVE_GB", "SM_LANE_BUILD_GB"):
        fixture.monkeypatch.delenv(variable)

    def low_space(_path: Path) -> int:
        return 40 * GB - 1

    fixture.monkeypatch.setattr(worktree, "free_bytes", low_space)
    _ = refused(fixture, "big")
    assert not (fixture.tmp / "big").exists()
    assert not fixture.gh_calls


def test_usage_lists_worktrees_and_ranks_reclaimable_builds(
    fixture: Fixture,
) -> None:
    small = landed_lane(fixture, "a-small")
    large = landed_lane(fixture, "z-large")
    _ = fixture.git("merge", "-q", "--ff-only", "a-small")
    _ = fixture.git("merge", "-q", "--no-edit", "z-large")
    _ = fixture.git("update-ref", "refs/remotes/origin/main", "main")
    original = lane_with_target(fixture, "fresh", "main")
    fresh = fixture.tmp / "fresh lane"
    _ = fixture.git("worktree", "move", str(original), str(fresh))
    _ = (large / "target/debug/out").write_bytes(b"x" * 8192)

    assert run(("usage",)) == 0
    lines = fixture.capsys.readouterr().out.splitlines()
    header, *rows = lines
    assert header.split() == [
        "TARGET",
        "ON",
        "MAIN",
        "RECLAIMABLE",
        "BRANCH",
        "WORKTREE",
    ]
    assert FrozenOrderedSet(
        path for *_, path in (line.split("  ") for line in rows)
    ) == FrozenOrderedSet(
        map(str, (fixture.repo, fixture.seed, small, large, fresh))
    )
    assert next(line for line in lines if line.endswith(str(large))).split()[
        :5
    ] == ["0.0", "GB", "yes", "0.0", "GB"]
    assert next(line for line in lines if line.endswith(str(fresh))).split()[
        :4
    ] == ["0.0", "GB", "no", "-"]

    fixture.monkeypatch.setenv("SM_LANE_MAX", "3")
    message = refused(fixture, "capped")
    assert message.index(str(large)) < message.index(str(small))
    assert str(fresh) not in message


def test_target_size_counts_each_linked_file_once(fixture: Fixture) -> None:
    build = lane_with_target(fixture, "build") / "target"
    output = build / "debug/out"
    _ = output.write_bytes(b"x" * 8192)
    shared = fixture.built / "deps/x.rlib"
    os.link(shared, build / "shared")
    os.link(output, build / "also-output")
    size, reclaimable = worktree.target_sizes(build)
    assert reclaimable == output.stat().st_blocks * 512
    assert size - reclaimable == shared.stat().st_blocks * 512


def test_prune_keeps_a_landed_build_while_the_gate_holds_its_lock(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    git_dir = Path(fixture.git("rev-parse", "--absolute-git-dir", cwd=landed))
    gate = git_dir / "gate.pid"
    with gate.open("w", encoding="utf-8") as held:
        _ = held.write(str(os.getpid()))
        fcntl.flock(held, fcntl.LOCK_EX)
        assert run(("prune",)) == 0
        assert (landed / "target").is_dir()
        assert str(landed) in fixture.capsys.readouterr().out
    assert run(("prune",)) == 0
    assert not (landed / "target").exists()


def test_prune_holds_the_gate_lock_while_removing_a_target(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    git_dir = Path(fixture.git("rev-parse", "--absolute-git-dir", cwd=landed))
    gate = git_dir / "gate.pid"
    assert run(("prune", "--dry-run")) == 0
    assert not gate.exists()

    def start_gate_during_remove(target: Path) -> None:
        assert gate.is_file()
        with gate.open("a+b") as held, pytest.raises(BlockingIOError):
            fcntl.flock(held, fcntl.LOCK_SH | fcntl.LOCK_NB)
        (target / "debug/out").unlink()
        (target / "debug").rmdir()
        target.rmdir()

    fixture.monkeypatch.setattr("shutil.rmtree", start_gate_during_remove)
    assert run(("prune",)) == 0
    assert not (landed / "target").exists()


def test_prune_removes_a_build_after_its_tracked_origin_branch_is_deleted(
    fixture: Fixture,
) -> None:
    gone = lane_with_target(fixture, "gone")
    commit(fixture, gone, "gone.rs")
    _ = fixture.git("remote", "add", "origin", ".")
    _ = fixture.git("update-ref", "refs/remotes/origin/main", "main")
    _ = fixture.git("update-ref", "refs/remotes/origin/gone", "gone")
    _ = fixture.git("branch", "--set-upstream-to=origin/gone", "gone")

    assert run(("prune",)) == 0
    assert (gone / "target").is_dir()
    _ = fixture.git("update-ref", "-d", "refs/remotes/origin/gone")
    assert run(("prune", "--dry-run")) == 0
    assert (gone / "target").is_dir()
    assert run(("prune",)) == 0
    assert not (gone / "target").exists()
    assert (gone / "gone.rs").is_file()


def test_prune_deletes_only_landed_unheld_builds(fixture: Fixture) -> None:
    landed = landed_lane(fixture, "landed")
    fresh = lane_with_target(fixture, "fresh")
    ahead = lane_with_target(fixture, "ahead")
    commit(fixture, ahead, "new.rs")
    dirty = lane_with_target(fixture, "dirty", "landed")
    commit(fixture, dirty, "dirty.rs")
    _ = fixture.git("update-ref", "refs/remotes/origin/main", "dirty")
    _ = (dirty / "notes.txt").write_text("unsaved\n")
    assert run(("prune", "--dry-run")) == 0
    out = fixture.capsys.readouterr().out
    assert f"would remove {landed}/target (0.0 GB)" in out.splitlines()
    assert (landed / "target").is_dir()
    assert run(("prune",)) == 0
    out = fixture.capsys.readouterr().out.splitlines()
    assert not (landed / "target").exists()
    assert f"kept {fresh}/target: it has not landed" in out
    assert f"kept {ahead}/target: it has not landed" in out
    assert f"kept {dirty}/target: it has uncommitted changes" in out
    for kept in (fresh, ahead, dirty):
        assert (kept / "target").is_dir()
    assert (fixture.seed / "target").is_dir()


def test_prune_keeps_a_seed_found_by_its_marker_alone(fixture: Fixture) -> None:
    _ = fixture.git("update-ref", "refs/remotes/origin/main", "main")
    (fixture.seed / "target/.seeded").touch()
    for name in ("TEMP", "SM_SEED_DIR"):
        fixture.monkeypatch.delenv(name, raising=False)
    assert run(("prune",)) == 0
    assert run(("status",)) == 0
    assert str(fixture.seed) not in fixture.capsys.readouterr().out
    assert (fixture.built / "deps/x.rlib").is_file()


def test_prune_takes_a_lane_the_root_fixed_at_landing(fixture: Fixture) -> None:
    fixed = lane_with_target(fixture, "fixed")
    commit(fixture, fixed, "fixed.rs")
    _ = fixture.git("switch", "-q", "-c", "land/fixed")
    _ = fixture.git("cherry-pick", "-n", "fixed")
    _ = (fixture.repo / "fixed.rs").write_text("fixed by the root\n")
    _ = fixture.git("commit", "-q", "-a", "-C", "fixed")
    _ = fixture.git("update-ref", "refs/remotes/origin/main", "land/fixed")
    assert run(("prune", "--dry-run")) == 0
    out = fixture.capsys.readouterr().out.splitlines()
    assert f"would remove {fixed}/target (0.0 GB)" in out


def test_status_marks_a_quiet_lane_silent_and_held_work_dirty(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    quiet = lane_with_target(fixture, "quiet")
    commit(fixture, quiet, "work.rs")
    _ = (quiet / "notes.txt").write_text("unsaved\n", encoding="utf-8")
    fixture.monkeypatch.setenv("SM_LANE_CHECK_IN", "0")
    assert run(("status",)) == 0
    rows = fixture.capsys.readouterr().out.splitlines()
    assert any(
        row.startswith("landed ")
        and "  landed  " in row
        and "SILENT" not in row
        for row in rows
    )
    quiet_row = next(row for row in rows if row.startswith("quiet "))
    assert "SILENT" in quiet_row
    assert "DIRTY: uncommitted changes" in quiet_row
    assert "DIRTY: 1 commits origin lacks" in quiet_row
    assert str(landed) in "".join(rows)


@pytest.mark.parametrize(
    "flags",
    [
        FrozenList(()),
        FrozenList(("--issue",)),
        FrozenList(("--issue", "x")),
        FrozenList(("--issue", "0")),
        FrozenList(("--issue", "7", "--no-issue")),
        FrozenList(("--no-issue", "--no-issue")),
        FrozenList(("--isue", "7")),
        FrozenList(("--issue", "7", "--unblocked")),
        FrozenList(("--issue", "7", "--unblocked", " ")),
        FrozenList(("--issue", "7", "--unblocked", "a", "--unblocked", "b")),
        FrozenList(("--no-issue", "--unblocked", "a")),
        FrozenList(("--unblocked", "a")),
    ],
)
def test_add_takes_its_issues_or_no_issue(
    fixture: Fixture, flags: FrozenList[str]
) -> None:
    status = run(("add", "bad", str(fixture.tmp / "bad"), "main", *flags))
    assert status == 2
    assert not (fixture.tmp / "bad").exists()
    assert not fixture.gh_calls


def test_add_claims_each_issue_and_status_names_them(fixture: Fixture) -> None:
    out = fixture.add(
        "claimed",
        "main",
        {},
        FrozenList(("--issue", "12", "--issue", "40", "--issue", "12")),
    )
    assert "worktree: claimed #12: assigned to you, In progress" in out
    assert "worktree: claimed #40: assigned to you, In progress" in out
    query = (
        "project item-list 1 --owner JimLundin --format json --limit 500"
        " -q .items[] | select(.content.number == {}) | .id"
    )
    assert fixture.gh_calls == FrozenList((
        BLOCKED_BY.format(12),
        BLOCKED_BY.format(40),
        ASSIGN.format(12),
        query.format(12),
        SET_STATUS,
        ASSIGN.format(40),
        query.format(40),
        SET_STATUS,
    ))
    _ = fixture.add("unowned", "main", {})
    assert len(fixture.gh_calls) == 8, "--no-issue called gh"
    assert run(("status",)) == 0
    rows = fixture.capsys.readouterr().out.splitlines()
    assert any(row.startswith("claimed  #12 #40  ") for row in rows), rows
    assert any(row.startswith("unowned  no issue  ") for row in rows), rows


def claim_failure(fixture: Fixture, environment: Mapping[str, str]) -> str:
    out = fixture.add(
        "unclaimed", "main", environment, FrozenList(("--issue", "9"))
    )
    assert (fixture.tmp / "unclaimed/.git").exists()
    assert "worktree: standards (STANDARDS) are at" in out
    assert "worktree: audit standards (STANDARDS_AUDIT) are at" in out
    assert "worktree: CLAIM FAILED for #9: " in out
    assert "Claim it by hand: gh issue edit 9 --add-assignee @me" in out
    assert run(("status",)) == 0
    status = fixture.capsys.readouterr().out
    assert any(row.startswith("unclaimed  #9  ") for row in status.splitlines())
    return out


def test_a_gh_failure_keeps_the_lane_and_says_how_to_claim(
    fixture: Fixture,
) -> None:
    out = claim_failure(fixture, {"FAKE_GH_FAIL": "issue edit"})
    assert "gh issue edit: HTTP 401: Bad credentials" in out
    assert len(fixture.gh_calls) == 2


def test_an_issue_off_the_board_is_a_failed_claim(fixture: Fixture) -> None:
    out = claim_failure(fixture, {"FAKE_GH_ITEM": ""})
    assert "#9 is not on the sm-decomp board" in out
    assert len(fixture.gh_calls) == 3


def test_a_hung_gh_times_out(fixture: Fixture) -> None:
    fixture.monkeypatch.setattr(worktree, "GH_SECONDS", 1)
    out = claim_failure(fixture, {"FAKE_GH_HANG": "project item-edit"})
    assert "gh project item-edit timed out after 1 s" in out


def fade_blocks_screens_arrival(fixture: Fixture) -> None:
    closed = {
        "number": 12,
        "state": "closed",
        "html_url": "https://github.com/JimLundin/sm-decomp/issues/12",
    }
    fade = {
        "number": FADE_NUMBER,
        "state": "open",
        "html_url": FADE_URL,
        "title": "Share the fade count and light types",
    }
    fixture.monkeypatch.setenv(
        "FAKE_GH_BLOCKED_BY_1091", json.dumps([[closed], [fade]])
    )


def assert_no_lane(fixture: Fixture, lane: str) -> None:
    assert not (fixture.tmp / lane).exists()
    assert not fixture.git("branch", "--list", lane)


def test_an_open_dependency_prevents_all_claims(fixture: Fixture) -> None:
    fade_blocks_screens_arrival(fixture)
    lane = "screens-arrival"
    status = run((
        "add",
        lane,
        str(fixture.tmp / lane),
        "main",
        "--issue",
        "12",
        "--issue",
        "1091",
    ))
    assert status == 1
    assert_no_lane(fixture, lane)
    assert fixture.gh_calls == FrozenList((
        BLOCKED_BY.format(12),
        BLOCKED_BY.format(1091),
    ))
    error = fixture.capsys.readouterr().err
    assert "1091" in error
    assert f"gh issue view {FADE_URL}" in error
    assert error.count("gh issue view") == 1


def test_an_override_claims_the_blocked_issue_and_prints_its_reason(
    fixture: Fixture,
) -> None:
    fade_blocks_screens_arrival(fixture)
    reason = "The fade mechanism is on the agreed base."
    out = fixture.add(
        "screens-arrival",
        "main",
        {},
        FrozenList(("--unblocked", reason, "--issue", "1091")),
    )
    first, second, *_ = fixture.gh_calls
    assert first == BLOCKED_BY.format(1091)
    assert second == ASSIGN.format(1091)
    audit = next(line for line in out.splitlines() if "coord-log:" in line)
    assert "screens-arrival" in audit
    assert "#1091" in audit
    assert reason in audit


def test_closed_dependencies_allow_a_claim(fixture: Fixture) -> None:
    closed = {"number": FADE_NUMBER, "state": "closed", "html_url": FADE_URL}
    _ = fixture.add(
        "ready",
        "main",
        {"FAKE_GH_BLOCKED_BY_1091": json.dumps([[closed]])},
        FrozenList(("--issue", "1091")),
    )
    first, second, *_ = fixture.gh_calls
    assert first == BLOCKED_BY.format(1091)
    assert second == ASSIGN.format(1091)


@pytest.mark.parametrize(
    "environment",
    [
        {"FAKE_GH_FAIL": "api --paginate"},
        {"FAKE_GH_BLOCKED_BY_1091": "not JSON"},
        {"FAKE_GH_BLOCKED_BY_1091": "[[{}]]"},
    ],
)
def test_an_unreadable_dependency_list_prevents_even_an_override(
    fixture: Fixture, environment: Mapping[str, str]
) -> None:
    for name, value in environment.items():
        fixture.monkeypatch.setenv(name, value)
    status = run((
        "add",
        "unknown",
        str(fixture.tmp / "unknown"),
        "main",
        "--issue",
        "1091",
        "--unblocked",
        "The dependency should be closed.",
    ))
    assert status == 1
    assert_no_lane(fixture, "unknown")
    assert fixture.gh_calls == FrozenList((BLOCKED_BY.format(1091),))
    assert "#1091" in fixture.capsys.readouterr().err


def test_a_missing_gh_prevents_add_with_an_issue(fixture: Fixture) -> None:
    fixture.monkeypatch.setattr(worktree, "GH", str(fixture.tmp / "no-gh"))
    status = run((
        "add",
        "nogh",
        str(fixture.tmp / "nogh"),
        "main",
        "--issue",
        "9",
    ))
    assert status == 1
    assert_no_lane(fixture, "nogh")
    assert "#9" in fixture.capsys.readouterr().err


def test_an_unowned_python_add_still_checks_the_cap(fixture: Fixture) -> None:
    fixture.monkeypatch.setenv("SM_LANE_MAX", "0")
    status = worktree.add(
        "landing", fixture.tmp / "landing", "main", fixture.seed, fixture.repo
    )
    assert status == 3
    assert_no_lane(fixture, "landing")
    assert not fixture.gh_calls


@pytest.mark.parametrize("audit_pin", ["112233", ""])
def test_standards_uses_the_configured_checkouts(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    audit_pin: str,
) -> None:
    python_pin = "aabbcc"
    config = tmp_path / "tools/pyproject.toml"
    config.parent.mkdir()
    _ = config.write_text(
        f"""[tool.uv.sources]
ordered = {{ rev = "{python_pin}" }}
"""
        + (
            f"""
[tool.sm_tools.standards]

audit = "{audit_pin}"
"""
            if audit_pin
            else ""
        )
    )
    full = tmp_path / "sm-standards" / python_pin
    audit = tmp_path / "sm-standards" / audit_pin
    for runner in (full / "rust/check.sh", full / "python/check.sh"):
        runner.parent.mkdir(parents=True)
        _ = runner.write_text("")
    if audit_pin:
        (audit / "rust").mkdir(parents=True)
        _ = (audit / "rust/check.sh").write_text("")
    monkeypatch.setenv("TEMP", str(tmp_path))
    monkeypatch.delenv("STANDARDS", raising=False)
    monkeypatch.delenv("STANDARDS_AUDIT", raising=False)
    monkeypatch.chdir(tmp_path)

    assert run(("standards",)) == 0
    output = capsys.readouterr().out
    assert f"standards (STANDARDS) are at {full}" in output
    if audit_pin:
        assert f"audit standards (STANDARDS_AUDIT) are at {audit}" in output
    else:
        assert "STANDARDS_AUDIT" not in output
