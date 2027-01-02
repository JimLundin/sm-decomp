from contextlib import ExitStack, contextmanager, suppress
from os import killpg
from pathlib import Path
from shutil import which
from signal import SIGKILL
from subprocess import Popen
from sys import executable
from threading import current_thread, main_thread
from typing import TypedDict, Unpack
lazy from collections.abc import Generator
lazy from typing import IO

from std.collections import FrozenList, FrozenOrderedDict
from std.command import CAPTURE, INHERIT, Argv, Stops, executed
lazy from std.collections import OrderedMapping, OrderedSequence
lazy from std.command import Exited

from sm_tools.shell.infrastructure.shared import completed


def interpreter() -> str:
    return executable


def installed(name: str, *, search_path: str | None) -> str | None:
    return which(name, path=search_path)


type _Redirect = int | IO[str] | IO[bytes] | None


class ProcessOptions(TypedDict, total=False, closed=True):
    stdin: _Redirect
    stdout: _Redirect
    stderr: _Redirect
    cwd: Path | None
    env: OrderedMapping[str, str] | None


def _terminate(child: Popen[str], *, own_group: bool) -> None:
    try:
        if own_group:
            with suppress(ProcessLookupError):
                killpg(child.pid, SIGKILL)
        else:
            child.kill()
    finally:
        _ = child.wait()


@contextmanager
def running(
    arguments: OrderedSequence[str],
    *,
    errors: str | None = None,
    **options: Unpack[ProcessOptions],
) -> Generator[Popen[str]]:
    own_group = current_thread() is main_thread()
    env = options.get("env")
    with (
        Popen(
            FrozenList.of(arguments),
            stdin=options.get("stdin"),
            stdout=options.get("stdout"),
            stderr=options.get("stderr"),
            cwd=options.get("cwd"),
            env=FrozenOrderedDict(source=env.items())
            if env is not None
            else None,
            text=True,
            encoding="utf-8",
            errors=errors,
            start_new_session=own_group,
        ) as child,
    ):
        aborted = ExitStack()
        try:
            _ = aborted.callback(_terminate, child, own_group=own_group)
            yield child
            if child.returncode is not None:
                _ = aborted.pop_all()
        finally:
            aborted.close()


def captured(
    arguments: OrderedSequence[str],
    *,
    env: OrderedMapping[str, str] | None,
    cwd: Path | None,
    stdin: bytes | None,
    capture_stderr: bool,
) -> Exited:
    process = Argv(*arguments) >> executed(
        stdin=stdin if stdin is not None else INHERIT,
        stderr=CAPTURE if capture_stderr else INHERIT,
        env=env,
        cwd=cwd,
        stops=Stops.GROUP
        if current_thread() is main_thread()
        else Stops.COMMAND,
    )
    return completed(process)
