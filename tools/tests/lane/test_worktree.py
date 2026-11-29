import contextlib
import fcntl
import os
import signal
from dataclasses import dataclass
lazy from collections.abc import Generator, Mapping
lazy from pathlib import Path

import pytest
from ordered import FrozenList, FrozenOrderedDict

from sm_tools.lane.shell import worktree
from sm_tools.lane.shell.worktree import run
from sm_tools.shell.process import git_out

IDENTITY = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "worktree-check",
    "GIT_AUTHOR_EMAIL": "worktree-check@localhost",
    "GIT_COMMITTER_NAME": "worktree-check",
    "GIT_COMMITTER_EMAIL": "worktree-check@localhost",
})
LOCKS = FrozenList((".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"))
DEP_INFO = FrozenList(("deps/x.d", ".fingerprint/x-1/dep-lib-x"))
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

    def git(self, *arguments: str, cwd: Path | None = None) -> str:
        return git_out(*arguments, cwd=cwd or self.repo).strip()

    def add(self, lane: str, base: str, environment: Mapping[str, str]) -> str:
        for name, value in environment.items():
            self.monkeypatch.setenv(name, value)
        status = run(("add", lane, str(self.tmp / lane), base))
        out = self.capsys.readouterr().out
        assert status == 0, out
        return out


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
    (standards / "python").mkdir(parents=True)
    _ = (standards / "python/check.sh").write_text("")
    monkeypatch.setenv("STANDARDS", str(standards))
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


def pidfile(fixture: Fixture, path: Path) -> Path:
    return Path(
        fixture.git(
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "gate.pid",
            cwd=path,
        )
    )


@contextlib.contextmanager
def gate_running(fixture: Fixture, path: Path, pid: int) -> Generator[None]:
    with pidfile(fixture, path).open("w", encoding="utf-8") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        _ = held.write(f"{pid}\n")
        held.flush()
        yield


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
    status = run(("add", lane, str(fixture.tmp / lane), "main"))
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


def test_add_refuses_a_lane_the_disk_has_no_room_for(fixture: Fixture) -> None:
    fixture.monkeypatch.setenv("SM_LANE_RESERVE_GB", "100000000")
    assert "under the 100000000 GB reserve" in refused(fixture, "big")


def test_prune_deletes_only_landed_unheld_builds(fixture: Fixture) -> None:
    landed = landed_lane(fixture, "landed")
    fresh = lane_with_target(fixture, "fresh")
    ahead = lane_with_target(fixture, "ahead")
    commit(fixture, ahead, "new.rs")
    dirty = lane_with_target(fixture, "dirty")
    _ = (dirty / "notes.txt").write_text("unsaved\n")
    gated = lane_with_target(fixture, "gated")
    with gate_running(fixture, gated, os.getpid()):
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
    assert (
        f"kept {gated}/target: its gate is running (pid {os.getpid()})" in out
    )
    for kept in (fresh, ahead, dirty, gated):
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


def test_stop_signals_the_gate_of_a_branch(fixture: Fixture) -> None:
    gated = lane_with_target(fixture, "gated")
    sent: list[tuple[int, int]] = []

    def gate_of(path: Path) -> int | None:
        return 4242 if path == gated else None

    def kill(pid: int, number: int) -> None:
        sent.append((pid, number))

    fixture.monkeypatch.setattr(worktree, "live_gate", gate_of)
    fixture.monkeypatch.setattr(os, "kill", kill)
    assert run(("stop", "gated")) == 0
    assert sent == [(4242, signal.SIGTERM)]
    assert f"stopped gate 4242 in {gated}" in fixture.capsys.readouterr().out
    assert run(("stop", "nobody")) == 1


def test_a_pid_file_no_gate_holds_is_stale_and_stop_leaves_its_process(
    fixture: Fixture,
) -> None:
    gated = lane_with_target(fixture, "gated")
    sent: list[tuple[int, int]] = []

    def kill(pid: int, number: int) -> None:
        sent.append((pid, number))

    _ = pidfile(fixture, gated).write_text(f"{os.getpid()}\n")
    assert worktree.live_gate(gated) is None
    fixture.monkeypatch.setattr(os, "kill", kill)
    assert run(("stop", "gated")) == 0
    assert sent == []
    with gate_running(fixture, gated, os.getpid()):
        assert worktree.live_gate(gated) == os.getpid()
