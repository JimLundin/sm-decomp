from contextlib import ExitStack, contextmanager
from fcntl import LOCK_EX, LOCK_NB, LOCK_SH, flock
from pathlib import Path
lazy from collections.abc import Generator

from sm_tools.shell.git import git

GATE_PID = "gate.pid"


def lock_path(worktree: Path) -> Path:
    found = git(
        str(worktree),
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        GATE_PID,
    )
    found.check_returncode()
    return Path(found.stdout.strip())


@contextmanager
def build_lock(worktree: Path) -> Generator[None]:
    with lock_path(worktree).open("a+b") as lock:
        flock(lock, LOCK_EX)
        yield


@contextmanager
def gate_available(worktree: Path, *, create: bool) -> Generator[bool]:
    with ExitStack() as stack:
        try:
            lock = stack.enter_context(
                lock_path(worktree).open("a+b" if create else "rb")
            )
        except FileNotFoundError:
            if create:
                raise
            yield True
            return
        mode = LOCK_EX if create else LOCK_SH
        try:
            flock(lock, mode | LOCK_NB)
        except BlockingIOError:
            yield False
        else:
            yield True
