from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from fcntl import LOCK_EX, flock
from os import environ, getpid, link, pathsep
from shutil import which
from sys import executable
from typing import Final, Literal, final
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.lane.worktree import ADD_LOCK
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.lane import worktree
from tests.ci.test_steps import toy_install

IDENTITY: Final = FrozenOrderedDict.of({
    "GIT_AUTHOR_NAME": "worktree-check",
    "GIT_AUTHOR_EMAIL": "worktree-check@localhost",
    "GIT_COMMITTER_NAME": "worktree-check",
    "GIT_COMMITTER_EMAIL": "worktree-check@localhost",
})
LOCKS: Final = FrozenList(
    ".cargo-lock",
    ".cargo-build-lock",
    ".cargo-artifact-lock",
)
DEP_INFO: Final = FrozenList("deps/x.d", ".fingerprint/x-1/dep-lib-x")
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
    "import sys; from sm_tools.shell.interfaces.lane.worktree import run;"
    " sys.exit(run(sys.argv[1:]))"
)
PYTHON_ADD: Final = (
    "import sys; from pathlib import Path;"
    " from sm_tools.shell.interfaces.lane.worktree import add, build_resources;"
    " sys.exit(add('landing', path=Path(sys.argv[1]), base='main',"
    " resources=build_resources(Path(sys.argv[2])), repo=Path(sys.argv[3])))"
)
MOVE: Final = "home issue move sm-decomp {} status in-progress"
ASSIGN: Final = "home issue assign sm-decomp {}"
NO_ISSUE: Final = FrozenList("--no-issue")
NOTHING: Final = FrozenOrderedDict[str, str]()
SOURCES: Final = FrozenOrderedDict.of({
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
        return FrozenList.of(text.splitlines())

    @property
    def gh_calls(self) -> FrozenList[str]:
        return FrozenList.of(map(command_of, self.tool_log))

    def git(self, *arguments: str, cwd: Path | None = None) -> str:
        done = output(
            "git",
            "-C",
            str(cwd or self.repo),
            *arguments,
            env=self.environment,
        )
        assert done.returncode == 0, done.stderr.decode()
        return done.stdout.decode().strip()

    def run(
        self,
        *arguments: str,
        environment: OrderedMapping[str, str] = NOTHING,
    ) -> Ran:
        done = output(
            executable,
            "-c",
            WORKTREE,
            *arguments,
            cwd=self.repo,
            env=self.environment
            | FrozenOrderedDict(source=environment.items()),
        )
        return Ran(
            status=done.returncode,
            out=done.stdout.decode(),
            err=done.stderr.decode(),
        )

    def without(self, *names: str) -> Fixture:
        kept = FrozenOrderedDict.of_pairs(
            (name, value)
            for name, value in self.environment.items()
            if name not in names
        )
        return replace(self, environment=kept)

    def add(
        self,
        lane: str,
        base: str,
        environment: OrderedMapping[str, str] = NOTHING,
        flags: OrderedSequence[str] = NO_ISSUE,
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


def succeeded(ran: Ran) -> str:
    assert ran.status == 0, ran.text
    return ran.out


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
    return IDENTITY | FrozenOrderedDict.of({
        "SM_SEED_DIR": str(seed),
        "SM_LANE_RESERVE_GB": "0",
        "SM_LANE_BUILD_GB": "0",
        "STANDARDS": str(standards_checkout(tmp)),
        "PYTHONPATH": str(ROOT / "tools/src"),
        "PATH": f"{tools}{pathsep}{environ.get('PATH', '')}",
        "FAKE_TOOL_LOG": str(tmp / "tools.log"),
        "HOME": str(tmp),
        "GH_TOKEN": "set",
    })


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
    fixture: Fixture,
    lane: str,
    environment: OrderedMapping[str, str],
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
    check_lane(fixture, "copied", FrozenOrderedDict.of({"SM_SEED_COPY": "1"}))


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
    return FrozenList(
        "add",
        lane,
        str(fixture.tmp / lane),
        "main",
        "--issue",
        "7",
    )


def refused(ran: Ran) -> str:
    assert ran.status == 3, ran.text
    return ran.err


ONE_LANE: Final = FrozenOrderedDict.of({"SM_LANE_MAX": "1"})


def test_add_refuses_a_lane_past_the_most_worktrees_with_a_build(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    result = fixture.run(*refusing(fixture, "second"), environment=ONE_LANE)
    message = refused(result)
    assert "1 worktrees already hold a target/, the most is 1" in message
    assert f"lane worktree prune frees the builds of {landed}" in message
    assert not (fixture.tmp / "second").exists()
    assert not fixture.gh_calls, "a refused lane claimed its issue"


def test_concurrent_adds_share_the_final_build_slot(fixture: Fixture) -> None:
    (fixture.seed / "target/.seeded").touch()
    common = Path(
        fixture.git("rev-parse", "--path-format=absolute", "--git-common-dir")
    )
    branches = ("first", "second")

    def add(lane: str) -> int:
        return fixture.run(
            "add",
            lane,
            str(fixture.tmp / lane),
            "main",
            "--no-issue",
            environment=ONE_LANE,
        ).status

    with ThreadPoolExecutor(max_workers=2) as workers:
        with (common / ADD_LOCK).open("a+b") as lock:
            flock(lock, LOCK_EX)
            first, second = (workers.submit(add, lane) for lane in branches)
        assert FrozenList.of(sorted((first.result(), second.result()))) == (
            0,
            3,
        )
    assert (
        sum((fixture.tmp / lane / "target").is_dir() for lane in branches) == 1
    )


def test_add_refuses_even_if_a_prune_candidate_cannot_be_inspected(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    real_git = which("git") or "git"
    wrapper = fixture.tmp / "bin/git"
    code = f"""#!{executable}
from os import execv
from sys import argv

if argv[1:3] == ["-C", {str(landed)!r}] and "status" in argv[3:]:
    raise SystemExit(128)
execv({real_git!r}, ({real_git!r}, *argv[1:]))
"""
    _ = wrapper.write_text(code, encoding="utf-8")
    wrapper.chmod(0o755)
    result = fixture.run(*refusing(fixture, "second"), environment=ONE_LANE)
    message = refused(result)
    assert str(landed) not in message
    assert not (fixture.tmp / "second").exists()


def test_add_refuses_a_lane_the_disk_has_no_room_for(fixture: Fixture) -> None:
    space = FrozenOrderedDict.of({"SM_LANE_BUILD_GB": str(2**40)})
    result = fixture.run(*refusing(fixture, "big"), environment=space)
    _ = refused(result)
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
    assert FrozenOrderedSet.of(
        path for *_, path in (line.split("  ") for line in rows)
    ) == FrozenOrderedSet.of(
        map(str, (fixture.repo, fixture.seed, small, large, fresh))
    )
    assert next(line for line in lines if line.endswith(str(large))).split()[
        :5
    ] == [
        "0.0",
        "GB",
        "yes",
        "0.0",
        "GB",
    ]
    assert next(line for line in lines if line.endswith(str(fresh))).split()[
        :4
    ] == [
        "0.0",
        "GB",
        "no",
        "-",
    ]

    result = fixture.run(
        *refusing(fixture, "capped"),
        environment=FrozenOrderedDict.of({"SM_LANE_MAX": "3"}),
    )
    message = refused(result)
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


@pytest.mark.parametrize("kind", FrozenList("ordinary", "linked"))
def test_prune_keeps_nested_git_checkout(
    fixture: Fixture,
    kind: Literal["ordinary", "linked"],
) -> None:
    landed = landed_lane(fixture, "landed")
    nested = landed / "target/proofs/nested checkout"
    nested.parent.mkdir()
    repository = fixture.tmp / "foreign" if kind == "linked" else nested
    _ = fixture.git("clone", "-q", str(fixture.repo), str(repository))
    if kind == "linked":
        _ = fixture.git(
            "worktree", "add", "-q", "--detach", str(nested), cwd=repository
        )
    note = nested / "notes.txt"
    _ = note.write_text("uncommitted\n", encoding="utf-8")
    assert not fixture.git("status", "--porcelain", cwd=landed)

    usage = succeeded(fixture.run("usage"))
    planned = succeeded(fixture.run("prune", "--dry-run"))
    pruned = succeeded(fixture.run("prune"))

    assert note.read_text("utf-8") == "uncommitted\n"
    assert fixture.git("rev-parse", "--show-toplevel", cwd=nested) == str(
        nested
    )
    row = next(
        line for line in usage.splitlines() if line.endswith(str(landed))
    )
    assert row.split()[2:4] == ["yes", "-"]
    assert str(nested) in planned
    assert str(nested) in pruned


def test_prune_keeps_a_landed_build_while_the_gate_holds_its_lock(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    git_dir = Path(fixture.git("rev-parse", "--absolute-git-dir", cwd=landed))
    gate = git_dir / "gate.pid"
    with gate.open("w", encoding="utf-8") as held:
        pid = str(getpid())
        _ = held.write(pid)
        flock(held, LOCK_EX)
        held_prune = succeeded(fixture.run("prune"))
        assert (landed / "target").is_dir()
        assert str(landed) in held_prune
    assert fixture.run("prune").status == 0
    assert not (landed / "target").exists()


def test_prune_keeps_a_git_locked_worktree_build(fixture: Fixture) -> None:
    landed = landed_lane(fixture, "landed")
    target = landed / "target"
    _ = fixture.git("worktree", "lock", str(landed))

    usage = succeeded(fixture.run("usage"))
    dry_run = succeeded(fixture.run("prune", "--dry-run"))
    pruned = succeeded(fixture.run("prune"))

    row = next(
        line for line in usage.splitlines() if line.endswith(str(landed))
    )
    assert row.split()[2:4] == ["yes", "-"]
    reason = f"kept {target}: Git has locked the worktree"
    assert reason in dry_run
    assert reason in pruned
    assert target.is_dir()
    _ = fixture.git("worktree", "unlock", str(landed))
    _ = succeeded(fixture.run("prune"))
    assert not target.exists()


def test_prune_keeps_the_build_during_failed_ci_checks(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    target = landed / "target"
    checked = fixture.tmp / "bin/uv"
    script = f"""#!{executable}
from pathlib import Path
from subprocess import run
from sys import argv

assert argv[-1] == "run"
assert Path.cwd() == Path({str(landed)!r})
command = ({executable!r}, "-c", {WORKTREE!r}, "prune")
assert run(command, cwd={str(fixture.repo)!r}, check=False).returncode == 0
assert Path({str(target)!r}).is_dir()
raise SystemExit(17)
"""
    _ = checked.write_text(script, encoding="utf-8")
    checked.chmod(0o755)
    install = fixture.tmp / "installed"
    pins = toy_install(install)
    command = (
        "from pathlib import Path; from sys import argv; "
        "from sm_tools.core.ci.replay_data import Pins; "
        "from sm_tools.shell.interfaces.ci.steps import checks; "
        f"raise SystemExit(checks(argv[1], cwd=Path.cwd(), pins={pins!r}))"
    )
    done = output(
        executable,
        "-c",
        command,
        str(fixture.tmp / "standards"),
        cwd=landed,
        env=fixture.environment
        | FrozenOrderedDict.of({"SM_REPLAY_DATA": str(install)}),
    )

    assert done.returncode == 17
    assert target.is_dir()
    assert fixture.run("prune").status == 0
    assert not target.exists()


def test_prune_holds_the_gate_lock_while_removing_a_target(
    fixture: Fixture,
) -> None:
    landed = landed_lane(fixture, "landed")
    git_dir = Path(fixture.git("rev-parse", "--absolute-git-dir", cwd=landed))
    gate = git_dir / "gate.pid"
    assert fixture.run("prune", "--dry-run").status == 0
    assert not gate.exists()
    marker = fixture.tmp / "locked-during-removal"
    real_git = which("git") or "git"
    script = f"""#!{executable}
from fcntl import LOCK_NB, LOCK_SH, flock
from os import execv
from pathlib import Path
from sys import argv

if argv[1:3] == ["-C", {str(landed)!r}] and argv[-2:] == ["rev-parse", "HEAD"]:
    with Path({str(gate)!r}).open("rb") as held:
        try:
            flock(held, LOCK_SH | LOCK_NB)
        except BlockingIOError:
            Path({str(marker)!r}).touch()
execv({real_git!r}, ({real_git!r}, *argv[1:]))
"""
    wrapper = fixture.tmp / "bin/git"
    _ = wrapper.write_text(script, encoding="utf-8")
    wrapper.chmod(0o755)

    assert fixture.run("prune").status == 0
    assert marker.is_file()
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
    (landed / "target/external").symlink_to(
        fixture.repo, target_is_directory=True
    )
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
    assert (fixture.repo / ".git").is_dir()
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
    result = fixture.run(
        "status",
        environment=FrozenOrderedDict.of({"SM_LANE_CHECK_IN": "0"}),
    )
    listed = succeeded(result)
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
    FrozenList(
        FrozenList(),
        FrozenList("--issue"),
        FrozenList("--issue", "x"),
        FrozenList("--issue", "0"),
        FrozenList("--issue", "7", "--no-issue"),
        FrozenList("--no-issue", "--no-issue"),
        FrozenList("--isue", "7"),
    ),
)
def test_add_takes_its_issues_or_no_issue(
    fixture: Fixture,
    flags: OrderedSequence[str],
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
        FrozenList("--issue", "12", "--issue", "40", "--issue", "12"),
    )
    assert "worktree: claimed #12: assigned to you, in-progress" in out
    assert "worktree: claimed #40: assigned to you, in-progress" in out
    assert fixture.tool_log == FrozenList.of(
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
        FrozenOrderedDict.of({"FAKE_GH_TOKEN": "from-gh"}),
        FrozenList("--issue", "5"),
    )
    assert "from-gh" not in out
    token, move, *_ = fixture.tool_log
    assert token.startswith("gh auth token @")
    assert move == f"{MOVE.format(5)} @projects token=from-gh"


def assert_no_lane(fixture: Fixture, lane: str) -> None:
    assert not (fixture.tmp / lane).exists()
    assert not fixture.git("branch", "--list", lane)


def claiming(fixture: Fixture) -> FrozenList[str]:
    return FrozenList(
        "add",
        "unclaimed",
        str(fixture.tmp / "unclaimed"),
        "main",
        "--issue",
        "9",
    )


def claim_failure(fixture: Fixture, ran: Ran) -> str:
    assert ran.status == 1, ran.text
    assert_no_lane(fixture, "unclaimed")
    err = ran.err
    assert "worktree: CLAIM FAILED for #9: " in err
    hand = f"Claim it by hand: cd ~/projects && {MOVE.format(9)} && {ASSIGN.format(9)}"
    assert hand in err
    return err


def test_a_blocked_issue_stops_add_with_homes_reason(fixture: Fixture) -> None:
    result = fixture.run(
        *claiming(fixture),
        environment=FrozenOrderedDict.of({"FAKE_TOOL_FAIL": MOVE.format(9)}),
    )
    err = claim_failure(
        fixture,
        result,
    )
    assert "Work starts once everything blocking it is built" in err
    assert fixture.gh_calls == FrozenList(MOVE.format(9))


def test_a_failed_assign_stops_add(fixture: Fixture) -> None:
    result = fixture.run(
        *claiming(fixture),
        environment=FrozenOrderedDict.of({"FAKE_TOOL_FAIL": ASSIGN.format(9)}),
    )
    _ = claim_failure(
        fixture,
        result,
    )
    assert fixture.gh_calls == FrozenList(MOVE.format(9), ASSIGN.format(9))


def test_a_hung_home_times_out(fixture: Fixture) -> None:
    command = (
        "from sys import argv; from os import environ; from std.result import Err; "
        "from sm_tools.shell.interfaces.lane.worktree import home; "
        "assert isinstance(home(argv[1:], environment=environ, timeout=0.5), Err)"
    )
    environment = fixture.environment | FrozenOrderedDict.of({
        "FAKE_TOOL_HANG": MOVE.format(9),
    })
    checked = output(
        executable,
        "-c",
        command,
        "home",
        "issue",
        "move",
        "sm-decomp",
        "9",
        "status",
        "in-progress",
        cwd=fixture.repo,
        env=environment,
    )

    assert checked.returncode == 0, checked.stderr.decode()
    assert fixture.gh_calls == (MOVE.format(9),)
    assert_no_lane(fixture, "claimed")


def test_a_missing_home_stops_add(fixture: Fixture) -> None:
    (fixture.tmp / "bin/home").unlink()
    git_folder = Path(which("git") or "git").parent
    path = FrozenOrderedDict.of({
        "PATH": f"{fixture.tmp / 'bin'}{pathsep}{git_folder}"
    })
    result = fixture.run(*claiming(fixture), environment=path)
    err = claim_failure(fixture, result)
    assert "home issue move could not start" in err


def test_an_unowned_python_add_still_checks_the_cap(fixture: Fixture) -> None:
    done = output(
        executable,
        "-c",
        PYTHON_ADD,
        str(fixture.tmp / "landing"),
        str(fixture.seed),
        str(fixture.repo),
        env=fixture.environment | FrozenOrderedDict.of({"SM_LANE_MAX": "0"}),
    )
    assert done.returncode == 3, done.stdout + done.stderr
    assert_no_lane(fixture, "landing")
    assert not fixture.gh_calls


def pinned_checkout(
    full: Path,
    *,
    environment: OrderedMapping[str, str],
) -> str:
    full.mkdir()
    _ = output("git", "init", "-q", cwd=full, env=environment, check=True)
    (full / "checks").mkdir()
    (full / "checks/pyproject.toml").touch()
    _ = output("git", "add", "checks", cwd=full, env=environment, check=True)
    _ = output(
        "git", "commit", "-qm", "checks", cwd=full, env=environment, check=True
    )
    return (
        output(
            "git", "rev-parse", "HEAD", cwd=full, env=environment, check=True
        )
        .stdout.decode()
        .strip()
    )


def test_standards_uses_the_pinned_checkout(tmp_path: Path) -> None:
    full = tmp_path / "standards"
    environment = IDENTITY | FrozenOrderedDict.of({
        "TEMP": str(tmp_path),
        "PATH": environ.get("PATH", ""),
        "PYTHONPATH": str(ROOT / "tools/src"),
    })
    pin = pinned_checkout(full, environment=environment)
    config = tmp_path / "pyproject.toml"
    _ = config.write_text(
        f'[tool.uv.sources]\nchecks = {{ rev = "{pin}" }}\n', encoding="utf-8"
    )
    cached = tmp_path / "sm-standards" / pin
    cached.parent.mkdir()
    _ = full.rename(cached)
    found = output(
        executable, "-c", WORKTREE, "standards", cwd=tmp_path, env=environment
    )
    assert found.returncode == 0
    assert f"standards (STANDARDS) are at {cached}" in found.stdout.decode()

    _ = output(
        "git",
        "commit",
        "--allow-empty",
        "-qm",
        "updated",
        cwd=cached,
        env=environment,
        check=True,
    )
    explicit = environment | FrozenOrderedDict.of({"STANDARDS": str(cached)})
    refused = output(
        executable, "-c", WORKTREE, "standards", cwd=tmp_path, env=explicit
    )
    assert refused.returncode == 1
