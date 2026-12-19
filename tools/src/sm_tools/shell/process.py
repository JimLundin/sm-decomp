import sys
from contextlib import ExitStack, contextmanager, suppress
from io import StringIO
from os import killpg
from pathlib import Path
from signal import SIGKILL
from subprocess import PIPE, STDOUT, CompletedProcess, Popen
from threading import current_thread, main_thread
from time import perf_counter
from typing import TypedDict, Unpack
lazy from collections.abc import Callable, Generator
lazy from typing import IO

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    ReadableMapping,
    ReadableSequence,
)

lazy from sm_tools.core.engine_runner import timing

type _Redirect = int | IO[str] | IO[bytes] | None


@contextmanager
def measured(
    subject: str, arguments: ReadableSequence[str] = ()
) -> Generator[None]:
    if "--help" in arguments or "-h" in arguments:
        yield
        return
    start = perf_counter()
    try:
        yield
    finally:
        line = timing(subject, seconds=perf_counter() - start)
        _ = sys.stderr.write(f"{line}\n")


class _ProcessOptions(TypedDict, total=False, closed=True):
    stdin: _Redirect
    stdout: _Redirect
    stderr: _Redirect
    cwd: str | Path | None
    env: ReadableMapping[str, str] | None


def _terminate[T: (str, bytes)](child: Popen[T], *, own_group: bool) -> None:
    try:
        if own_group:
            with suppress(ProcessLookupError):
                killpg(child.pid, SIGKILL)
        else:
            child.kill()
    finally:
        _ = child.wait()


@contextmanager
def _managed[T: (str, bytes)](
    child: Popen[T], *, own_group: bool
) -> Generator[Popen[T]]:
    with child:
        aborted = ExitStack()
        try:
            _ = aborted.callback(_terminate, child, own_group=own_group)
            yield child
            if child.returncode is not None:
                _ = aborted.pop_all()
        finally:
            aborted.close()


def _completed[T: (str, bytes)](
    child: Popen[T],
    *,
    check: bool,
    timeout: float | None = None,
    payload: T | None = None,
) -> CompletedProcess[T]:
    stdout, stderr = child.communicate(payload, timeout=timeout)
    result = CompletedProcess(child.args, child.wait(), stdout, stderr)
    if check:
        result.check_returncode()
    return result


@contextmanager
def running(
    arguments: ReadableSequence[str | Path],
    *,
    errors: str | None = None,
    **options: Unpack[_ProcessOptions],
) -> Generator[Popen[str]]:
    own_group = current_thread() is main_thread()
    env = options.get("env")
    child = Popen(
        FrozenList(arguments),
        stdin=options.get("stdin"),
        stdout=options.get("stdout"),
        stderr=options.get("stderr"),
        cwd=options.get("cwd"),
        env=FrozenOrderedDict(env.items()) if env is not None else None,
        text=True,
        encoding="utf-8",
        errors=errors,
        start_new_session=own_group,
    )
    with _managed(child, own_group=own_group):
        yield child


def foreground(
    arguments: ReadableSequence[str | Path],
    *,
    timeout: float | None = None,
    check: bool = False,
    **options: Unpack[_ProcessOptions],
) -> CompletedProcess[str]:
    with running(arguments, **options) as child:
        return _completed(child, check=check, timeout=timeout)


def timed(
    *arguments: str,
    timeout: float,
    cwd: Path | None = None,
    env: ReadableMapping[str, str] | None = None,
) -> CompletedProcess[str]:
    return foreground(
        arguments, stdout=PIPE, stderr=PIPE, cwd=cwd, env=env, timeout=timeout
    )


def output(
    *arguments: str | Path,
    env: ReadableMapping[str, str] | None = None,
    cwd: str | Path | None = None,
    stdin: bytes | None = None,
    check: bool = False,
    capture_stderr: bool = True,
) -> CompletedProcess[bytes]:
    own_group = current_thread() is main_thread()
    child = Popen(
        arguments,
        stdin=PIPE if stdin is not None else None,
        stdout=PIPE,
        stderr=PIPE if capture_stderr else None,
        env=FrozenOrderedDict(env.items()) if env is not None else None,
        cwd=cwd,
        start_new_session=own_group,
    )
    with _managed(child, own_group=own_group):
        return _completed(child, check=check, payload=stdin)


def streamed(
    *arguments: str,
    cwd: str | Path | None = None,
    env: ReadableMapping[str, str] | None = None,
    check: bool = False,
) -> int:
    return foreground(arguments, cwd=cwd, env=env, check=check).returncode


def lines(
    *arguments: str,
    consume: Callable[[str], None],
    cwd: str | Path | None = None,
    env: ReadableMapping[str, str] | None = None,
) -> int:
    with running(
        arguments,
        cwd=cwd,
        env=env,
        stdout=PIPE,
        stderr=STDOUT,
        errors="replace",
    ) as child:
        stdout: IO[str] | None = child.stdout
        for line in stdout or ():
            consume(line)
        return child.wait()


def tee(
    *arguments: str,
    cwd: str | Path | None = None,
    env: ReadableMapping[str, str] | None = None,
) -> tuple[int, str]:
    with StringIO() as captured:

        def printed(line: str) -> None:
            _ = sys.stdout.write(line)
            _ = sys.stdout.flush()
            _ = captured.write(line)

        status = lines(*arguments, cwd=cwd, env=env, consume=printed)
        return status, captured.getvalue()
