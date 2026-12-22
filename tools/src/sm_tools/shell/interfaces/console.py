import sys
from contextlib import contextmanager
from io import StringIO
from typing import Final
lazy from collections.abc import Generator
lazy from pathlib import Path

from std.collections import FrozenList
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.engine_runner import timing
from sm_tools.shell.application.process import lines
from sm_tools.shell.application.timing import timer

NO_ARGUMENTS: Final = FrozenList[str]()


@contextmanager
def measured(
    subject: str,
    arguments: OrderedSequence[str] = NO_ARGUMENTS,
) -> Generator[None]:
    if "--help" in arguments or "-h" in arguments:
        yield
        return
    elapsed = timer()
    try:
        yield
    finally:
        line = timing(subject, seconds=elapsed())
        _ = sys.stderr.write(f"{line}\n")


def tee(
    *arguments: str,
    cwd: Path | None = None,
    env: OrderedMapping[str, str] | None = None,
) -> tuple[int, str]:
    with StringIO() as captured:

        def printed(line: str) -> None:
            _ = sys.stdout.write(line)
            _ = sys.stdout.flush()
            _ = captured.write(line)

        status = lines(*arguments, cwd=cwd, env=env, consume=printed)
        return status, captured.getvalue()
