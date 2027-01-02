from contextlib import contextmanager
from contextvars import ContextVar
from fcntl import LOCK_EX, LOCK_NB, LOCK_SH, LOCK_UN, flock
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Final
lazy from collections.abc import Callable, Generator, Iterable
lazy from typing import BinaryIO, TextIO

from std.collections import FrozenList
from std.result import Err, Ok, catching

from sm_tools.shell.infrastructure import files

_IN_FILE_TASK: Final = ContextVar("in_file_task", default=False)


def current_directory() -> Path:
    return file_task(files.working_directory)


def user_home() -> Path:
    return file_task(files.home_directory)


def absolute_path(path: Path) -> Path:
    return path if path.is_absolute() else current_directory() / path


def file_task[**P, T](
    work: Callable[P, T],
    /,
    *args: P.args,
    **kwargs: P.kwargs,
) -> T:
    if _IN_FILE_TASK.get():
        return work(*args, **kwargs)

    def perform() -> Ok[T]:
        with _IN_FILE_TASK.set(True):
            return Ok(work(*args, **kwargs))

    return files.blocking_file(perform)


def read_bytes(path: Path) -> bytes:
    return file_task(path.read_bytes)


def read_text(path: Path) -> str:
    return file_task(path.read_text, encoding="utf-8")


def write_text(path: Path, text: str) -> None:
    _ = file_task(path.write_text, text, encoding="utf-8")


def resolved(path: Path, *, strict: bool = False) -> Path:
    return file_task(path.resolve, strict=strict)


def ensure_directory(path: Path) -> None:
    file_task(path.mkdir, parents=True, exist_ok=True)


def is_file(path: Path) -> bool:
    return file_task(path.is_file)


def is_directory(path: Path) -> bool:
    return file_task(path.is_dir)


@contextmanager
def temporary_directory(
    *,
    prefix: str | None = None,
    parent: Path | None = None,
) -> Generator[Path]:
    with file_task(TemporaryDirectory, prefix=prefix, dir=parent) as directory:
        yield Path(directory)


@contextmanager
def text_output(path: Path, *, append: bool = False) -> Generator[TextIO]:
    with file_task(
        path.open, "a" if append else "w", encoding="utf-8"
    ) as stream:
        yield stream


def collected_paths[**P](
    paths: Callable[P, Iterable[Path]],
    /,
    *args: P.args,
    **kwargs: P.kwargs,
) -> FrozenList[Path]:
    return FrozenList.of(paths(*args, **kwargs))


def matching_files(folder: Path, pattern: str) -> FrozenList[Path]:
    return file_task(collected_paths, folder.glob, pattern)


def directory_entries(folder: Path) -> FrozenList[Path]:
    return file_task(collected_paths, folder.iterdir)


@contextmanager
def locked_file(
    file: BinaryIO | TextIO,
    *,
    exclusive: bool = True,
    waiting: Callable[[], None] | None = None,
) -> Generator[BinaryIO | TextIO]:
    mode = LOCK_EX if exclusive else LOCK_SH
    if waiting is not None:
        attempted = catching(BlockingIOError)(flock)(file, mode | LOCK_NB)
        match attempted:
            case Err():
                waiting()
            case _:
                pass
    flock(file, mode)
    try:
        yield file
    finally:
        flock(file, LOCK_UN)
