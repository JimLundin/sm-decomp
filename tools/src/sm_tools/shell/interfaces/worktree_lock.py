from contextlib import contextmanager
from fcntl import LOCK_EX, LOCK_NB, LOCK_SH, flock
from pathlib import Path
from typing import Final, assert_never
lazy from collections.abc import Generator
lazy from typing import BinaryIO

from std.result import Err, Ok, catching

from sm_tools.shell.application.io import file_task, locked_file
from sm_tools.shell.interfaces.git import git

GATE_PID: Final = "gate.pid"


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
    with file_task(lock_path(worktree).open, "a+b") as lock, locked_file(lock):
        yield


def opened_gate(place: Path, *, create: bool) -> BinaryIO | None:
    if create:
        return file_task(place.open, "a+b")
    match opened := catching(FileNotFoundError)(place.open)("rb"):
        case Ok(gate):
            return gate
        case Err():
            return None
        case _:
            assert_never(opened)


def locked(gate: BinaryIO, *, create: bool) -> bool:
    mode = LOCK_EX if create else LOCK_SH
    return isinstance(
        catching(BlockingIOError)(flock)(gate, mode | LOCK_NB), Ok
    )


@contextmanager
def gate_available(worktree: Path, *, create: bool) -> Generator[bool]:
    gate = opened_gate(lock_path(worktree), create=create)
    if gate is None:
        yield True
        return
    with gate:
        yield locked(gate, create=create)
