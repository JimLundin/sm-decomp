from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
lazy from collections.abc import Callable, Generator, Iterable

from std.collections import FrozenList
from std.effect import threaded
from std.result import Ok, raised
from std.runtime import run


def perform_io[**P, T](
    operation: Callable[P, T], /, *args: P.args, **kwargs: P.kwargs
) -> T:
    def called() -> Ok[T]:
        return Ok(operation(*args, **kwargs))

    return raised(run(threaded(called, catching=OSError), core_limit=1))


def collect_io[**P, T](
    operation: Callable[P, Iterable[T]], /, *args: P.args, **kwargs: P.kwargs
) -> FrozenList[T]:
    def collected() -> FrozenList[T]:
        return FrozenList(operation(*args, **kwargs))

    return perform_io(collected)


@contextmanager
def temporary_directory(
    *, prefix: str | None = None, parent: Path | None = None
) -> Generator[Path]:
    directory = perform_io(TemporaryDirectory, prefix=prefix, dir=parent)
    try:
        yield Path(directory.name)
    finally:
        perform_io(directory.cleanup)
