import fcntl
import os
import shutil
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from queue import Queue
from typing import BinaryIO
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.shell import steps
from sm_tools.lane.core.worktree import ADD_LOCK, GB, BuildUsage, Checkout
from sm_tools.lane.shell import worktree
from sm_tools.lane.shell.worktree import run
from sm_tools.shell.git import git

IDENTITY = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "worktree-check",
    "GIT_AUTHOR_EMAIL": "worktree-check@localhost",
    "GIT_COMMITTER_NAME": "worktree-check",
    "GIT_COMMITTER_EMAIL": "worktree-check@localhost",
})
LOCKS = FrozenList((".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"))
DEP_INFO = FrozenList(("deps/x.d", ".fingerprint/x-1/dep-lib-x"))
FAKE_TOOL = f"""#!{sys.executable}
import os
import sys
import time

args = [os.path.basename(sys.argv[0]), *sys.argv[1:]]
token = os.environ.get("GH_TOKEN")
with open(os.environ["FAKE_TOOL_LOG"], "a", encoding="utf-8") as log:
    log.write(" ".join(args) + f" @{{os.path.basename(os.getcwd())}} token={{token}}\\n")
called = " ".join(args)
if called == os.environ.get("FAKE_TOOL_HANG"):
    time.sleep(30)
if called == os.environ.get("FAKE_TOOL_FAIL"):
    print("home: refused sm-decomp #9: Work starts once everything blocking it is built")
    sys.exit(1)
if called == "gh auth token":
    print(os.environ.get("FAKE_GH_TOKEN", ""))
"""
MOVE = "home issue move sm-decomp {} status in-progress"
ASSIGN = "home issue assign sm-decomp {}"
NO_ISSUE = FrozenList(("--no-issue",))
SOURCES = FrozenOrderedDict({
    ".gitignore": "target/",
    "same.rs": "same",
    "changed.rs": "old",
    "deleted.rs": "gone",
})


def command_of(line: str) -> str:
    command, _, _ = line.partition(" @")
    return command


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
    def tool_log(self) -> FrozenList[str]:
        log = self.tmp / "tools.log"
        text = log.read_text("utf-8") if log.exists() else ""
        return FrozenList(text.splitlines())

    @property
    def gh_calls(self) -> FrozenList[str]:
        return FrozenList(map(command_of, self.tool_log))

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
    (standards / "checks").mkdir(parents=True)
    _ = (standards / "checks/pyproject.toml").write_text("")
    monkeypatch.setenv("STANDARDS", str(standards))
    tools = tmp_path / "bin"
    tools.mkdir()
    for name in ("gh", "home"):
        fake = tools / name
        _ = fake.write_text(FAKE_TOOL, "utf-8")
        fake.chmod(0o755)
    monkeypatch.setenv("PATH", str(tools), prepend=os.pathsep)
    monkeypatch.setenv("FAKE_TOOL_LOG", str(tmp_path / "tools.log"))
    monkeypatch.setenv("HOME", str(tmp_path))
    (tmp_path / "projects").mkdir()
    monkeypatch.setenv("GH_TOKEN", "set")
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
    assert f"lane worktree prune frees the builds of {landed}" in message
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


def test_prune_keeps_the_build_during_failed_ci_checks(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    target = landed / "target"

    def fail_checks(
        arguments: Sequence[str], *, cwd: Path | None, env: Mapping[str, str]
    ) -> int:
        assert cwd == landed
        assert not env
        assert arguments[-1] == "run"
        assert run(("prune",)) == 0
        assert target.is_dir()
        return 17

    fixture.monkeypatch.setattr(steps, "check_environment", dict)
    fixture.monkeypatch.setattr(steps, "stream_checks", fail_checks)
    assert steps.checks("/standards", cwd=landed) == 17
    assert run(("prune",)) == 0
    assert not target.exists()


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
    ],
)
def test_add_takes_its_issues_or_no_issue(
    fixture: Fixture, flags: FrozenList[str]
) -> None:
    status = run(("add", "bad", str(fixture.tmp / "bad"), "main", *flags))
    assert status == 2
    assert not (fixture.tmp / "bad").exists()
    assert not fixture.gh_calls


def test_add_claims_each_issue_through_home_and_status_names_them(
    fixture: Fixture,
) -> None:
    out = fixture.add(
        "claimed",
        "main",
        {},
        FrozenList(("--issue", "12", "--issue", "40", "--issue", "12")),
    )
    assert "worktree: claimed #12: assigned to you, in-progress" in out
    assert "worktree: claimed #40: assigned to you, in-progress" in out
    assert fixture.tool_log == FrozenList(
        f"{command} @projects token=set"
        for command in (
            MOVE.format(12),
            ASSIGN.format(12),
            MOVE.format(40),
            ASSIGN.format(40),
        )
    )
    _ = fixture.add("unowned", "main", {})
    assert len(fixture.gh_calls) == 4, "--no-issue ran home"
    assert run(("status",)) == 0
    rows = fixture.capsys.readouterr().out.splitlines()
    assert any(row.startswith("claimed  #12 #40  ") for row in rows), rows
    assert any(row.startswith("unowned  no issue  ") for row in rows), rows


def test_home_gets_the_gh_token_when_none_is_set(fixture: Fixture) -> None:
    fixture.monkeypatch.delenv("GH_TOKEN")
    out = fixture.add(
        "token",
        "main",
        {"FAKE_GH_TOKEN": "from-gh"},
        FrozenList(("--issue", "5")),
    )
    assert "from-gh" not in out
    token, move, *_ = fixture.tool_log
    assert token.startswith("gh auth token @")
    assert move == f"{MOVE.format(5)} @projects token=from-gh"


def assert_no_lane(fixture: Fixture, lane: str) -> None:
    assert not (fixture.tmp / lane).exists()
    assert not fixture.git("branch", "--list", lane)


def claim_failure(fixture: Fixture, environment: Mapping[str, str]) -> str:
    for name, value in environment.items():
        fixture.monkeypatch.setenv(name, value)
    status = run((
        "add",
        "unclaimed",
        str(fixture.tmp / "unclaimed"),
        "main",
        "--issue",
        "9",
    ))
    assert status == 1
    assert_no_lane(fixture, "unclaimed")
    err = fixture.capsys.readouterr().err
    assert "worktree: CLAIM FAILED for #9: " in err
    hand = f"Claim it by hand: cd ~/projects && {MOVE.format(9)} && {ASSIGN.format(9)}"
    assert hand in err
    return err


def test_a_blocked_issue_stops_add_with_homes_reason(fixture: Fixture) -> None:
    err = claim_failure(fixture, {"FAKE_TOOL_FAIL": MOVE.format(9)})
    assert "Work starts once everything blocking it is built" in err
    assert fixture.gh_calls == FrozenList((MOVE.format(9),))


def test_a_failed_assign_stops_add(fixture: Fixture) -> None:
    _ = claim_failure(fixture, {"FAKE_TOOL_FAIL": ASSIGN.format(9)})
    assert fixture.gh_calls == FrozenList((MOVE.format(9), ASSIGN.format(9)))


def test_a_hung_home_times_out(fixture: Fixture) -> None:
    fixture.monkeypatch.setattr(worktree, "GH_SECONDS", 1)
    err = claim_failure(fixture, {"FAKE_TOOL_HANG": MOVE.format(9)})
    assert "home issue move timed out after 1 s" in err


def test_a_missing_home_stops_add(fixture: Fixture) -> None:
    (fixture.tmp / "bin/home").unlink()
    git_folder = Path(shutil.which("git") or "git").parent
    fixture.monkeypatch.setenv(
        "PATH", f"{fixture.tmp / 'bin'}{os.pathsep}{git_folder}"
    )
    err = claim_failure(fixture, {})
    assert "home issue move could not start" in err


def test_an_unowned_python_add_still_checks_the_cap(fixture: Fixture) -> None:
    fixture.monkeypatch.setenv("SM_LANE_MAX", "0")
    status = worktree.add(
        "landing", fixture.tmp / "landing", "main", fixture.seed, fixture.repo
    )
    assert status == 3
    assert_no_lane(fixture, "landing")
    assert not fixture.gh_calls


def test_standards_uses_the_pinned_checkout(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    full = tmp_path / "standards"
    full.mkdir()
    git(str(full), "init", "-q").check_returncode()
    (full / "checks").mkdir()
    _ = (full / "checks/pyproject.toml").write_text("")
    git(str(full), "add", "checks").check_returncode()
    for name, value in IDENTITY.items():
        monkeypatch.setenv(name, value)
    git(str(full), "commit", "-qm", "checks").check_returncode()
    pin = git(str(full), "rev-parse", "HEAD").stdout.strip()
    config = tmp_path / "tools/pyproject.toml"
    config.parent.mkdir()
    _ = config.write_text(
        f"""[tool.uv.sources]
checks = {{ rev = "{pin}" }}
"""
    )
    cached = tmp_path / "sm-standards" / pin
    cached.parent.mkdir()
    _ = full.rename(cached)
    full = cached
    monkeypatch.setenv("TEMP", str(tmp_path))
    monkeypatch.delenv("STANDARDS", raising=False)
    monkeypatch.chdir(tmp_path)

    assert run(("standards",)) == 0
    output = capsys.readouterr().out
    assert f"standards (STANDARDS) are at {full}" in output

    monkeypatch.setenv("STANDARDS", str(full))
    git(
        str(full), "commit", "--allow-empty", "-qm", "updated"
    ).check_returncode()
    assert run(("standards",)) == 1
