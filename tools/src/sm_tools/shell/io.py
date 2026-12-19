from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
lazy from collections.abc import Callable, Generator

from std.result import catching, raised


def perform_io[**P, T](
    operation: Callable[P, T], /, *args: P.args, **kwargs: P.kwargs
) -> T:
    return raised(catching(OSError)(operation)(*args, **kwargs))


@contextmanager
def temporary_directory(
    *, prefix: str | None = None, parent: Path | None = None
) -> Generator[Path]:
    with perform_io(TemporaryDirectory, prefix=prefix, dir=parent) as directory:
        yield Path(directory)
