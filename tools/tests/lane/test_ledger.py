import os
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
lazy from pathlib import Path

import pytest
from ordered import FrozenList

from sm_tools.lane.core.ledger import (
    Activity,
    Item,
    LedgerError,
    chosen,
    from_toml,
    row,
    to_toml,
)
from sm_tools.lane.shell.ledger import read, run
from sm_tools.shell.process import git_out

IDENTITY = FrozenList((
    "-c",
    "user.name=ledger",
    "-c",
    "user.email=ledger@invalid",
))
NOW = 1_800_000_000.0


@dataclass(frozen=True, slots=True)
class Lanes:
    root: Path
    capsys: pytest.CaptureFixture[str]

    def lanes(self, *arguments: str) -> tuple[int, str]:
        status = run(arguments)
        captured = self.capsys.readouterr()
        return status, captured.out + captured.err

    def worktree(self, name: str) -> Path:
        path = self.root / name
        path.mkdir()
        _ = git_out("init", "-q", "-b", name, str(path))
        _ = (path / "file.txt").write_text(name, encoding="utf-8")
        _ = git_out(*IDENTITY, "add", "-A", cwd=path)
        _ = git_out(*IDENTITY, "commit", "-q", "-m", name, cwd=path)
        _ = git_out("update-ref", "refs/remotes/origin/main", "HEAD", cwd=path)
        return path


@pytest.fixture
def lanes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> Lanes:
    monkeypatch.setenv("TEMP", str(tmp_path))
    return Lanes(tmp_path, capsys)


def test_the_ledger_round_trips() -> None:
    items = FrozenList((
        Item("camera", "integrator", "lane/camera", group="room", check_in=45),
        Item(
            "quote", "observer", 'lane/"q"', note="a \\ path", state="waiting"
        ),
    ))
    assert from_toml(to_toml(items)) == items


def test_an_unknown_field_is_refused() -> None:
    with pytest.raises(LedgerError):
        _ = from_toml('[item.a]\nrole = "r"\nbranch = "b"\ncolour = "red"\n')


def test_a_quiet_item_past_its_check_in_is_silent() -> None:
    item = Item("camera", "integrator", "lane/camera", check_in=30)
    quiet = Activity(NOW - 31 * 60, None, None)
    assert row(item, quiet, NOW).endswith("31m  SILENT")
    recent = Activity(NOW - 29 * 60, None, None)
    assert not row(item, recent, NOW).endswith("SILENT")


def test_a_live_gate_is_activity_now() -> None:
    item = Item("camera", "integrator", "lane/camera")
    assert row(item, Activity(None, 4242, None), NOW).endswith(
        "now  gate 4242 running"
    )


def test_stop_refuses_an_unknown_or_ambiguous_name() -> None:
    items = FrozenList((
        Item("one", "integrator", "lane/shared"),
        Item("two", "observer", "lane/shared"),
    ))
    with pytest.raises(LedgerError):
        _ = chosen(items, "lane/shared")
    with pytest.raises(LedgerError):
        _ = chosen(items, "nobody")
    assert chosen(items, "two").role == "observer"


def test_status_shows_silent_and_dirty_items(
    lanes: Lanes, monkeypatch: pytest.MonkeyPatch
) -> None:
    clock = lanes.root / "clock"
    clock.touch()
    old = clock.stat().st_mtime - 3 * 3600
    with monkeypatch.context() as patched:
        for name in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
            patched.setenv(name, f"@{int(old)} +0000")
        quiet = lanes.worktree("quiet")
    for path in quiet.rglob("*"):
        os.utime(path, (old, old), follow_symlinks=False)
    ended = lanes.worktree("ended")
    _ = (ended / "unsaved.txt").write_text("x", encoding="utf-8")
    assert (
        lanes.lanes("add", "quiet", "integrator", "quiet", f"worktree={quiet}")[
            0
        ]
        == 0
    )
    assert (
        lanes.lanes("add", "ended", "observer", "ended", f"worktree={ended}")[0]
        == 0
    )
    assert lanes.lanes("end", "ended")[0] == 0
    status, out = lanes.lanes("status")
    assert status == 0, out
    rows = out.splitlines()
    assert any(
        line.startswith("quiet") and line.endswith("SILENT") for line in rows
    )
    assert any(
        line.startswith("ended") and line.endswith("DIRTY: uncommitted changes")
        for line in rows
    )


def test_concurrent_sets_lose_no_update(lanes: Lanes) -> None:
    for name in ("a", "b", "c", "d"):
        assert lanes.lanes("add", name, "observer", f"lane/{name}")[0] == 0

    def note(name: str) -> int:
        return run(("set", name, f"note=set {name}"))

    with ThreadPoolExecutor(max_workers=4) as pool:
        done = list(pool.map(note, "abcd"))
    assert done == [0, 0, 0, 0]
    assert [item.note for item in read()] == [
        "set a",
        "set b",
        "set c",
        "set d",
    ]


def test_stop_names_the_agent_and_stops_nothing_on_a_wrong_name(
    lanes: Lanes,
) -> None:
    assert (
        lanes.lanes("add", "camera", "integrator", "lane/camera", "agent=a-17")[
            0
        ]
        == 0
    )
    status, out = lanes.lanes("stop", "lane/camera")
    assert status == 0, out
    assert "stop agent a-17: integrator on lane/camera" in out.splitlines()
    status, out = lanes.lanes("stop", "lane/other")
    assert status == 1
    assert "stopped nothing" in out


def test_a_bad_field_or_state_is_refused(lanes: Lanes) -> None:
    assert lanes.lanes("add", "a", "observer", "lane/a", "colour=red")[0] == 1
    assert lanes.lanes("add", "a", "observer", "lane/a", "state=lost")[0] == 1
    assert lanes.lanes("add", "a", "observer", "lane/a")[0] == 0
    assert lanes.lanes("add", "a", "observer", "lane/a")[0] == 1
