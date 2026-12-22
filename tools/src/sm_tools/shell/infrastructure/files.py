from pathlib import Path
lazy from collections.abc import Callable

from std import blocking
lazy from std.effect import Cancelled, Effect, Fork
lazy from std.result import Ok

from sm_tools.shell.infrastructure.shared import completed


def working_directory() -> Path:
    return Path.cwd()


def home_directory() -> Path:
    return Path.home()


def joined[T](worker: Fork[T, Exception]) -> Effect[T, Exception | Cancelled]:
    return worker.joined()


def blocking_file[T](operation: Callable[[], Ok[T]]) -> T:
    task = blocking.call(operation, catching=Exception).forked()
    return completed(task >> joined)
