from asyncio import to_thread
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
lazy from collections.abc import Callable, Generator
lazy from typing import TextIO

from std.effect import effect
from std.result import Ok
from std.runtime import run


@effect
async def blocking[**P, T](
    work: Callable[P, T], /, *args: P.args, **kwargs: P.kwargs
) -> Ok[T]:
    return Ok(await to_thread(work, *args, **kwargs))


def file_task[**P, T](
    work: Callable[P, T], /, *args: P.args, **kwargs: P.kwargs
) -> T:
    return run(blocking(work, *args, **kwargs), core_limit=1).value


def read_bytes(path: Path) -> bytes:
    return file_task(path.read_bytes)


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
    *, prefix: str | None = None, parent: Path | None = None
) -> Generator[Path]:
    with TemporaryDirectory(prefix=prefix, dir=parent) as directory:
        yield Path(directory)


@contextmanager
def text_output(path: Path, *, append: bool = False) -> Generator[TextIO]:
    with path.open("a" if append else "w", encoding="utf-8") as stream:
        yield stream
