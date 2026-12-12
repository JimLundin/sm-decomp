import fcntl
import shutil
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from fcntl import LOCK_EX, LOCK_NB, LOCK_SH, flock
from os import environ, getpid, link, pathsep
from queue import Queue
from shutil import which
from sys import executable
from typing import BinaryIO, Final, final
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record

from sm_tools.lane.core.worktree import ADD_LOCK, GB, BuildUsage, Checkout
from sm_tools.lane.shell import worktree
from sm_tools.lane.shell.worktree import run
from sm_tools.shell import process

IDENTITY: Final = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "worktree-check",
    "GIT_AUTHOR_EMAIL": "worktree-check@localhost",
    "GIT_COMMITTER_NAME": "worktree-check",
    "GIT_COMMITTER_EMAIL": "worktree-check@localhost",
})
LOCKS: Final = FrozenList((
    ".cargo-lock",
    ".cargo-build-lock",
    ".cargo-artifact-lock",
))
DEP_INFO: Final = FrozenList(("deps/x.d", ".fingerprint/x-1/dep-lib-x"))
FAKE_TOOL: Final = f"""#!{executable}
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
WORKTREE: Final = (
    "import sys; from sm_tools.lane.shell.worktree import run;"
    " sys.exit(run(sys.argv[1:]))"
)
PYTHON_ADD: Final = (
    "import sys; from pathlib import Path;"
    " from sm_tools.lane.shell.worktree import add;"
    " sys.exit(add('landing', Path(sys.argv[1]), 'main',"
    " Path(sys.argv[2]), Path(sys.argv[3])))"
)
MOVE: Final = "home issue move sm-decomp {} status in-progress"
ASSIGN: Final = "home issue assign sm-decomp {}"
NO_ISSUE: Final = FrozenList(("--no-issue",))
NOTHING: Final = FrozenOrderedDict[str, str]()
SOURCES: Final = FrozenOrderedDict({
    ".gitignore": "target/",
    "same.rs": "same",
    "changed.rs": "old",
    "deleted.rs": "gone",
})


def command_of(line: str) -> str:
    command, _, _ = line.partition(" @")
    return command


@final
@record
class Ran:
    status: int
    out: str
    err: str

    @property
    def text(self) -> str:
        return self.out + self.err


@final
@record
class Fixture:
    tmp: Path
    repo: Path
    seed: Path
    environment: FrozenOrderedDict[str, str]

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
        done = process.run(
            ("git", "-C", str(cwd or self.repo), *arguments),
            environment=self.environment,
        )
        assert done.status == 0, done.output()
        return done.stdout.decode().strip()

    def run(
        self, *arguments: str, environment: Mapping[str, str] = NOTHING
    ) -> Ran:
        done = process.run(
            (executable, "-c", WORKTREE, *arguments),
            cwd=self.repo,
            environment=self.environment | FrozenOrderedDict(environment),
        )
        return Ran(
            status=done.status,
            out=done.stdout.decode(),
            err=done.stderr.decode(),
        )

    def without(self, *names: str) -> Fixture:
        kept = FrozenOrderedDict(
            (name, value)
            for name, value in self.environment.items()
            if name not in names
        )
        return replace(self, environment=kept)

    def add(
        self,
        lane: str,
        base: str,
        environment: Mapping[str, str] = NOTHING,
        flags: Sequence[str] = NO_ISSUE,
    ) -> str:
        ran = self.run(
            "add",
            lane,
            str(self.tmp / lane),
            base,
            *flags,
            environment=environment,
        )
        assert ran.status == 0, ran.text
        return ran.text


def in_process(
    fixture: Fixture,
    monkeypatch: pytest.MonkeyPatch,
    environment: Mapping[str, str] = NOTHING,
) -> None:
    for name, value in (
        fixture.environment | FrozenOrderedDict(environment)
    ).items():
        monkeypatch.setenv(name, value)
    monkeypatch.chdir(fixture.repo)


def succeeded(ran: Ran) -> str:
    assert ran.status == 0, ran.text
    return ran.out


def ran_here(
    arguments: Sequence[str], capsys: pytest.CaptureFixture[str]
) -> Ran:
    status = run(arguments)
    captured = capsys.readouterr()
    return Ran(status=status, out=captured.out, err=captured.err)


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


def fake_tools(tmp: Path) -> Path:
    tools = tmp / "bin"
    tools.mkdir()
    for name in ("gh", "home"):
        fake = tools / name
        _ = fake.write_text(FAKE_TOOL, "utf-8")
        fake.chmod(0o755)
    return tools


def standards_checkout(tmp: Path) -> Path:
    standards = tmp / "standards"
    (standards / "checks").mkdir(parents=True)
    _ = (standards / "checks/pyproject.toml").write_text("")
    return standards


def lane_environment(tmp: Path, seed: Path) -> FrozenOrderedDict[str, str]:
    tools = fake_tools(tmp)
    (tmp / "projects").mkdir()
    return (
        FrozenOrderedDict(environ)
        | IDENTITY
        | FrozenOrderedDict({
            "SM_SEED_DIR": str(seed),
            "SM_LANE_RESERVE_GB": "0",
            "SM_LANE_BUILD_GB": "0",
            "STANDARDS": str(standards_checkout(tmp)),
            "PATH": f"{tools}{pathsep}{environ.get('PATH', '')}",
            "FAKE_TOOL_LOG": str(tmp / "tools.log"),
            "HOME": str(tmp),
            "GH_TOKEN": "set",
        })
    )


def seed_history(made: Fixture) -> None:
    _ = made.git("init", "-q", "-b", "main", ".")
    _ = made.git("config", "commit.gpgsign", "false")
    for path, text in SOURCES.items():
        _ = (made.repo / path).write_text(text + "\n")
    _ = made.git("add", "-A")
    _ = made.git("commit", "-q", "-m", "seed")
    _ = made.git("worktree", "add", "-q", "--detach", str(made.seed), "HEAD")
    build_seed(made.seed)
    _ = (made.repo / "changed.rs").write_text("new\n")
    _ = made.git("rm", "-q", "deleted.rs")
    _ = (made.repo / "added.rs").write_text("added\n")
    _ = made.git("add", "-A")
    _ = made.git("commit", "-q", "-m", "base")


@pytest.fixture
def fixture(tmp_path: Path) -> Fixture:
    repo = tmp_path / "repo"
    repo.mkdir()
    seed = tmp_path / "seed"
    made = Fixture(
        tmp=tmp_path,
        repo=repo,
        seed=seed,
        environment=lane_environment(tmp_path, seed),
    )
    seed_history(made)
    return made


def check_lane(
    fixture: Fixture, lane: str, environment: Mapping[str, str]
) -> None:
    (fixture.seed / "target/.seeded").touch()
    assert f"{lane} the build" in fixture.add(lane, "main", environment)
    path = fixture.tmp / lane
    built = path / "target/debug"
    assert fixture.git("rev-parse", "HEAD", cwd=path) == fixture.git(
        "rev-parse", "main"
    )
    assert (built / "deps/x.rlib").read_text() == "built\n"
    assert not (path / "target/release").exists()
    assert linked(built / "deps/x.rlib", fixture.built / "deps/x.rlib") == (
        lane == "linked"
    )
    check_private_files(fixture.built, built)
    rlib = built / "deps/x.rlib"
    assert newer(path / "changed.rs", rlib), "a changed source looks built"
    assert newer(path / "added.rs", rlib), "an added source looks built"
    assert not newer(path / "same.rs", rlib), (
        "an unchanged source looks changed"
    )
    assert not fixture.git("status", "--porcelain", cwd=path)


def check_private_files(seed: Path, built: Path) -> None:
    for lock in LOCKS:
        assert (seed / lock).is_file(), f"the seed's {lock} is missing"
        (built / lock).touch()
        assert not linked(built / lock, seed / lock), f"{lock} is shared"
    for info in DEP_INFO:
        assert (built / info).read_text() == "info\n"
        assert not linked(built / info, seed / info), f"{info} is shared"
        _ = (built / info).write_text("rewritten\n")
        assert (seed / info).read_text() == "info\n"


def test_an_unbuilt_seed_starts_cold(fixture: Fixture) -> None:
    assert "first build is cold" in fixture.add("cold", "HEAD")
    assert not (fixture.tmp / "cold/target").exists()


def test_a_lane_links_the_seed_build(fixture: Fixture) -> None:
    check_lane(fixture, "linked", NOTHING)


def test_sm_seed_copy_copies_the_seed_build(fixture: Fixture) -> None:
    check_lane(fixture, "copied", FrozenOrderedDict({"SM_SEED_COPY": "1"}))


def test_a_changed_build_configuration_rebuilds_everything(
    fixture: Fixture,
) -> None:
    (fixture.seed / "target/.seeded").touch()
    _ = (fixture.repo / "Cargo.toml").write_text("[workspace]\n")
    _ = fixture.git("add", "Cargo.toml")
    _ = fixture.git("commit", "-q", "-m", "configure")
    out = fixture.add("configured", "main")
    assert "Cargo.toml changed since" in out
    path = fixture.tmp / "configured"
    rlib = path / "target/debug/deps/x.rlib"
    assert newer(path / "same.rs", rlib), "an unchanged source looks built"


def lane_with_target(fixture: Fixture, lane: str, base: str = "main") -> Path:
    _ = fixture.add(lane, base)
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


def refusing(fixture: Fixture, lane: str) -> FrozenList[str]:
    return FrozenList((
        "add",
        lane,
        str(fixture.tmp / lane),
        "main",
        "--issue",
        "7",
    ))


def refused(ran: Ran) -> str:
    assert ran.status == 3, ran.text
    return ran.err


ONE_LANE: Final = FrozenOrderedDict({"SM_LANE_MAX": "1"})


def test_add_refuses_a_lane_past_the_most_worktrees_with_a_build(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    message = refused(
        fixture.run(*refusing(fixture, "second"), environment=ONE_LANE)
    )
    assert "1 worktrees already hold a target/, the most is 1" in message
    assert f"worktree prune frees the builds of {landed}" in message
    assert not (fixture.tmp / "second").exists()
    assert not fixture.gh_calls, "a refused lane claimed its issue"


def test_concurrent_adds_share_the_final_build_slot(
    fixture: Fixture, monkeypatch: pytest.MonkeyPatch
) -> None:
    (fixture.seed / "target/.seeded").touch()
    in_process(fixture, monkeypatch, ONE_LANE)
    arrived: Queue[None] = Queue()
    start: Queue[None] = Queue()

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

    monkeypatch.setattr(fcntl, "flock", race_for_slot)
    branches = ("first", "second")
    with ThreadPoolExecutor(max_workers=2) as workers:
        results = workers.map(add, branches)
        for _ in branches:
            arrived.get(timeout=10)
        for _ in branches:
            start.put(None)
        assert FrozenList(sorted(results)) == (0, 3)
    assert (
        sum((fixture.tmp / lane / "target").is_dir() for lane in branches) == 1
    )


def test_add_refuses_even_if_a_prune_candidate_cannot_be_inspected(
    fixture: Fixture,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _ = landed_lane(fixture, "landed")
    in_process(fixture, monkeypatch, ONE_LANE)

    def unavailable(
        _checkout: Checkout, _repo: Path, *, lane: bool
    ) -> BuildUsage:
        assert lane
        raise PermissionError

    monkeypatch.setattr(worktree, "build_usage", unavailable)
    _ = refused(ran_here(refusing(fixture, "second"), capsys))
    assert not (fixture.tmp / "second").exists()


def test_add_refuses_a_lane_the_disk_has_no_room_for(
    fixture: Fixture,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    in_process(fixture, monkeypatch)
    for variable in ("SM_LANE_RESERVE_GB", "SM_LANE_BUILD_GB"):
        monkeypatch.delenv(variable)

    def low_space(_path: Path) -> int:
        return 40 * GB - 1

    monkeypatch.setattr(worktree, "free_bytes", low_space)
    _ = refused(ran_here(refusing(fixture, "big"), capsys))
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

    usage = succeeded(fixture.run("usage"))
    lines = usage.splitlines()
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

    message = refused(
        fixture.run(
            *refusing(fixture, "capped"),
            environment=FrozenOrderedDict({"SM_LANE_MAX": "3"}),
        )
    )
    assert message.index(str(large)) < message.index(str(small))
    assert str(fresh) not in message


def test_target_size_counts_each_linked_file_once(fixture: Fixture) -> None:
    build = lane_with_target(fixture, "build") / "target"
    output = build / "debug/out"
    _ = output.write_bytes(b"x" * 8192)
    shared = fixture.built / "deps/x.rlib"
    link(shared, build / "shared")
    link(output, build / "also-output")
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
        _ = held.write(str(getpid()))
        flock(held, LOCK_EX)
        held_prune = succeeded(fixture.run("prune"))
        assert (landed / "target").is_dir()
        assert str(landed) in held_prune
    assert fixture.run("prune").status == 0
    assert not (landed / "target").exists()


def test_prune_holds_the_gate_lock_while_removing_a_target(
    fixture: Fixture, monkeypatch: pytest.MonkeyPatch
) -> None:
    landed = landed_lane(fixture, "landed")
    git_dir = Path(fixture.git("rev-parse", "--absolute-git-dir", cwd=landed))
    gate = git_dir / "gate.pid"
    assert fixture.run("prune", "--dry-run").status == 0
    assert not gate.exists()

    def start_gate_during_remove(target: Path) -> None:
        assert gate.is_file()
        with gate.open("a+b") as held, pytest.raises(BlockingIOError):
            flock(held, LOCK_SH | LOCK_NB)
        (target / "debug/out").unlink()
        (target / "debug").rmdir()
        target.rmdir()

    in_process(fixture, monkeypatch)
    monkeypatch.setattr(shutil, "rmtree", start_gate_during_remove)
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

    assert fixture.run("prune").status == 0
    assert (gone / "target").is_dir()
    _ = fixture.git("update-ref", "-d", "refs/remotes/origin/gone")
    assert fixture.run("prune", "--dry-run").status == 0
    assert (gone / "target").is_dir()
    assert fixture.run("prune").status == 0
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
    planned = succeeded(fixture.run("prune", "--dry-run"))
    assert f"would remove {landed}/target (0.0 GB)" in planned.splitlines()
    assert (landed / "target").is_dir()
    out = succeeded(fixture.run("prune")).splitlines()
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
    unset = fixture.without("TEMP", "SM_SEED_DIR")
    pruned = succeeded(unset.run("prune"))
    listed = succeeded(unset.run("status"))
    assert str(fixture.seed) not in pruned + listed
    assert (fixture.built / "deps/x.rlib").is_file()


def test_prune_takes_a_lane_the_root_fixed_at_landing(fixture: Fixture) -> None:
    fixed = lane_with_target(fixture, "fixed")
    commit(fixture, fixed, "fixed.rs")
    _ = fixture.git("switch", "-q", "-c", "land/fixed")
    _ = fixture.git("cherry-pick", "-n", "fixed")
    _ = (fixture.repo / "fixed.rs").write_text("fixed by the root\n")
    _ = fixture.git("commit", "-q", "-a", "-C", "fixed")
    _ = fixture.git("update-ref", "refs/remotes/origin/main", "land/fixed")
    planned = succeeded(fixture.run("prune", "--dry-run"))
    assert f"would remove {fixed}/target (0.0 GB)" in planned.splitlines()


def test_status_marks_a_quiet_lane_silent_and_held_work_dirty(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    quiet = lane_with_target(fixture, "quiet")
    commit(fixture, quiet, "work.rs")
    _ = (quiet / "notes.txt").write_text("unsaved\n", encoding="utf-8")
    listed = succeeded(
        fixture.run(
            "status", environment=FrozenOrderedDict({"SM_LANE_CHECK_IN": "0"})
        )
    )
    rows = listed.splitlines()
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
    FrozenList((
        FrozenList(()),
        FrozenList(("--issue",)),
        FrozenList(("--issue", "x")),
        FrozenList(("--issue", "0")),
        FrozenList(("--issue", "7", "--no-issue")),
        FrozenList(("--no-issue", "--no-issue")),
        FrozenList(("--isue", "7")),
    )),
)
def test_add_takes_its_issues_or_no_issue(
    fixture: Fixture, flags: Sequence[str]
) -> None:
    ran = fixture.run("add", "bad", str(fixture.tmp / "bad"), "main", *flags)
    assert ran.status == 2, ran.text
    assert not (fixture.tmp / "bad").exists()
    assert not fixture.gh_calls


def test_add_claims_each_issue_through_home_and_status_names_them(
    fixture: Fixture,
) -> None:
    out = fixture.add(
        "claimed",
        "main",
        NOTHING,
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
    _ = fixture.add("unowned", "main")
    assert len(fixture.gh_calls) == 4, "--no-issue ran home"
    listed = succeeded(fixture.run("status"))
    rows = listed.splitlines()
    assert any(row.startswith("claimed  #12 #40  ") for row in rows), rows
    assert any(row.startswith("unowned  no issue  ") for row in rows), rows


def test_home_gets_the_gh_token_when_none_is_set(fixture: Fixture) -> None:
    out = fixture.without("GH_TOKEN").add(
        "token",
        "main",
        FrozenOrderedDict({"FAKE_GH_TOKEN": "from-gh"}),
        FrozenList(("--issue", "5")),
    )
    assert "from-gh" not in out
    token, move, *_ = fixture.tool_log
    assert token.startswith("gh auth token @")
    assert move == f"{MOVE.format(5)} @projects token=from-gh"


def assert_no_lane(fixture: Fixture, lane: str) -> None:
    assert not (fixture.tmp / lane).exists()
    assert not fixture.git("branch", "--list", lane)


def claiming(fixture: Fixture) -> FrozenList[str]:
    return FrozenList((
        "add",
        "unclaimed",
        str(fixture.tmp / "unclaimed"),
        "main",
        "--issue",
        "9",
    ))


def claim_failure(fixture: Fixture, ran: Ran) -> str:
    assert ran.status == 1, ran.text
    assert_no_lane(fixture, "unclaimed")
    err = ran.err
    assert "worktree: CLAIM FAILED for #9: " in err
    hand = f"Claim it by hand: cd ~/projects && {MOVE.format(9)} && {ASSIGN.format(9)}"
    assert hand in err
    return err


def test_a_blocked_issue_stops_add_with_homes_reason(fixture: Fixture) -> None:
    err = claim_failure(
        fixture,
        fixture.run(
            *claiming(fixture),
            environment=FrozenOrderedDict({"FAKE_TOOL_FAIL": MOVE.format(9)}),
        ),
    )
    assert "Work starts once everything blocking it is built" in err
    assert fixture.gh_calls == FrozenList((MOVE.format(9),))


def test_a_failed_assign_stops_add(fixture: Fixture) -> None:
    _ = claim_failure(
        fixture,
        fixture.run(
            *claiming(fixture),
            environment=FrozenOrderedDict({"FAKE_TOOL_FAIL": ASSIGN.format(9)}),
        ),
    )
    assert fixture.gh_calls == FrozenList((MOVE.format(9), ASSIGN.format(9)))


def test_a_hung_home_times_out(
    fixture: Fixture,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    in_process(
        fixture,
        monkeypatch,
        FrozenOrderedDict({"FAKE_TOOL_HANG": MOVE.format(9)}),
    )
    monkeypatch.setattr(worktree, "GH_SECONDS", 1)
    err = claim_failure(fixture, ran_here(claiming(fixture), capsys))
    assert "home issue move timed out after 1 s" in err


def test_a_missing_home_stops_add(fixture: Fixture) -> None:
    (fixture.tmp / "bin/home").unlink()
    git_folder = Path(which("git") or "git").parent
    path = FrozenOrderedDict({
        "PATH": f"{fixture.tmp / 'bin'}{pathsep}{git_folder}"
    })
    err = claim_failure(
        fixture, fixture.run(*claiming(fixture), environment=path)
    )
    assert "home issue move could not start" in err


def test_an_unowned_python_add_still_checks_the_cap(fixture: Fixture) -> None:
    done = process.run(
        (
            executable,
            "-c",
            PYTHON_ADD,
            str(fixture.tmp / "landing"),
            str(fixture.seed),
            str(fixture.repo),
        ),
        environment=fixture.environment
        | FrozenOrderedDict({"SM_LANE_MAX": "0"}),
    )
    assert done.status == 3, done.stdout + done.stderr
    assert_no_lane(fixture, "landing")
    assert not fixture.gh_calls


def test_standards_uses_the_pinned_checkout(tmp_path: Path) -> None:
    pin = "aabbcc"
    config = tmp_path / "tools/pyproject.toml"
    config.parent.mkdir()
    _ = config.write_text(
        f"""[tool.uv.sources]
checks = {{ rev = "{pin}" }}
"""
    )
    full = tmp_path / "sm-standards" / pin
    (full / "checks").mkdir(parents=True)
    _ = (full / "checks/pyproject.toml").write_text("")
    pinned = FrozenOrderedDict(
        (name, value) for name, value in environ.items() if name != "STANDARDS"
    ) | FrozenOrderedDict({"TEMP": str(tmp_path)})
    done = process.run(
        (executable, "-c", WORKTREE, "standards"),
        cwd=tmp_path,
        environment=pinned,
    )
    assert done.status == 0, done.stdout + done.stderr
    assert f"standards (STANDARDS) are at {full}" in done.stdout.decode()
