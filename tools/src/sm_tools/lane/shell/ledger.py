import contextlib
import fcntl
import os
import signal
import sys
import tempfile
import time
from pathlib import Path
lazy from collections.abc import Generator, Sequence

from ordered import FrozenList

from sm_tools.lane.core.ledger import (
    USAGE,
    Activity,
    Item,
    LedgerError,
    added,
    assignments,
    chosen,
    from_toml,
    row,
    shown,
    stopping,
    to_toml,
    updated,
    with_fields,
)
from sm_tools.lane.shell.scratch import scratch
from sm_tools.lane.shell.worktree import live_gate
from sm_tools.shell.process import git

LANE_LOGS = FrozenList(("transcript.jsonl", "scan.log", "stderr.txt"))
SKIPPED = FrozenList(("target", ".git"))


def ledger() -> Path:
    return scratch() / "collab" / "ledger.toml"


@contextlib.contextmanager
def locked() -> Generator[None]:
    path = ledger()
    path.parent.mkdir(parents=True, exist_ok=True)
    with (path.parent / "ledger.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(lock, fcntl.LOCK_UN)


def read() -> FrozenList[Item]:
    try:
        return from_toml(ledger().read_text(encoding="utf-8"))
    except FileNotFoundError:
        return FrozenList()


def write(items: Sequence[Item]) -> None:
    path = ledger()
    handle, temporary = tempfile.mkstemp(prefix=".ledger.", dir=path.parent)
    with os.fdopen(handle, "w", encoding="utf-8") as written:
        _ = written.write(to_toml(items))
    _ = Path(temporary).replace(path)


def commit_time(path: str, ref: str) -> float | None:
    done = git(
        "log", "-1", "--format=%ct", ref, "--", cwd=Path(path) if path else None
    )
    stamp = done.stdout.strip()
    return float(stamp) if not done.returncode and stamp.isdigit() else None


def newest_file(root: Path) -> float | None:
    newest: float | None = None
    for folder, folders, names in os.walk(root):
        folders[:] = [name for name in folders if name not in SKIPPED]
        for name in names:
            with contextlib.suppress(OSError):
                stamp = (Path(folder) / name).lstat().st_mtime
                newest = stamp if newest is None else max(newest, stamp)
    return newest


def dirty(worktree: Path, branch: str) -> str | None:
    if not worktree.is_dir():
        return None
    status = git("status", "--porcelain", "--untracked-files=all", cwd=worktree)
    if status.stdout.strip():
        return "uncommitted changes"
    pushed = git(
        "rev-parse", "--verify", "-q", f"origin/{branch}", cwd=worktree
    )
    upstream = f"origin/{branch}" if not pushed.returncode else "origin/main"
    ahead = git("rev-list", "--count", f"{upstream}..HEAD", cwd=worktree)
    count = ahead.stdout.strip()
    if not ahead.returncode and count.isdigit() and int(count):
        return f"{count} commits {upstream} lacks"
    return None


def activity(item: Item) -> Activity:
    worktree = Path(item.worktree) if item.worktree else None
    times = [
        commit_time(item.worktree, item.branch) if worktree else None,
        commit_time(item.worktree, f"origin/{item.branch}")
        if worktree
        else None,
        newest_file(worktree) if worktree and worktree.is_dir() else None,
        *(
            (Path(item.lane_folder) / name).stat().st_mtime
            for name in LANE_LOGS
            if item.lane_folder and (Path(item.lane_folder) / name).is_file()
        ),
    ]
    known = [stamp for stamp in times if stamp is not None]
    gate = live_gate(worktree) if worktree and worktree.is_dir() else None
    return Activity(
        max(known) if known else None,
        gate,
        dirty(worktree, item.branch)
        if worktree and item.state == "ended"
        else None,
    )


def status() -> int:
    now = time.time()
    for item in read():
        found = activity(item)
        if shown(item, found):
            print(row(item, found, now))
    return 0


def stop(target: str) -> int:
    item = chosen(read(), target)
    worktree = Path(item.worktree) if item.worktree else None
    gate = live_gate(worktree) if worktree and worktree.is_dir() else None
    if gate is not None:
        with contextlib.suppress(ProcessLookupError):
            os.kill(gate, signal.SIGTERM)
    print("\n".join(stopping(item, gate)))
    return 0


def edit(arguments: Sequence[str]) -> int:
    with locked():
        items = read()
        match tuple(arguments):
            case ("add", name, role, branch, *rest):
                fields = assignments(rest)
                write(
                    added(items, with_fields(Item(name, role, branch), fields))
                )
            case ("set", name, *rest) if rest:
                write(updated(items, name, assignments(rest)))
            case ("end", name):
                write(updated(items, name, {"state": "ended"}))
            case _:
                print(USAGE, file=sys.stderr)
                return 2
    return 0


def dispatch(arguments: Sequence[str]) -> int:
    match tuple(arguments):
        case ("status",):
            return status()
        case ("stop", target):
            return stop(target)
        case (("add" | "set" | "end"), *_):
            return edit(arguments)
        case _:
            print(USAGE, file=sys.stderr)
            return 2


def run(arguments: Sequence[str]) -> int:
    try:
        return dispatch(arguments)
    except LedgerError as error:
        print(error, file=sys.stderr)
        return 1


def main() -> int:
    return run(sys.argv[1:])
