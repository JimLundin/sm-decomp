import sys
from contextlib import contextmanager
from io import StringIO
from pathlib import Path
from subprocess import (
    PIPE,
    STDOUT,
    CalledProcessError,
    CompletedProcess,
    Popen,
    run,
)
lazy from collections.abc import Callable, Generator
lazy from typing import IO

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.shell.io import perform_io


def timed(
    *arguments: str,
    timeout: float,
    cwd: Path | None = None,
    env: ReadableMapping[str, str] | None = None,
) -> CompletedProcess[str]:
    return perform_io(
        run,
        arguments,
        capture_output=True,
        text=True,
        cwd=cwd,
        env=FrozenOrderedDict(env.items()) if env is not None else None,
        timeout=timeout,
        check=False,
    )


def output(
    *arguments: str,
    env: ReadableMapping[str, str] | None = None,
    cwd: str | Path | None = None,
    stdin: bytes | None = None,
    check: bool = False,
    capture_stderr: bool = True,
) -> CompletedProcess[bytes]:
    return perform_io(
        run,
        arguments,
        input=stdin,
        stdout=PIPE,
        stderr=PIPE if capture_stderr else None,
        env=FrozenOrderedDict(env.items()) if env is not None else None,
        cwd=cwd,
        check=check,
    )


@contextmanager
def running(
    arguments: ReadableSequence[str],
    *,
    cwd: str | Path | None,
    env: ReadableMapping[str, str] | None,
    capture: bool,
) -> Generator[Popen[str]]:
    with perform_io(
        Popen,
        FrozenList(arguments),
        cwd=cwd,
        env=FrozenOrderedDict(env.items()) if env is not None else None,
        stdout=PIPE if capture else None,
        stderr=STDOUT if capture else None,
        encoding="utf-8",
        errors="replace",
    ) as child:
        try:
            yield child
        finally:
            if child.returncode is None:
                child.kill()
                _ = child.wait()


def streamed(
    *arguments: str,
    cwd: str | Path | None = None,
    env: ReadableMapping[str, str] | None = None,
    check: bool = False,
) -> int:
    with running(arguments, cwd=cwd, env=env, capture=False) as child:
        status = child.wait()
    if check and status:
        raise CalledProcessError(status, arguments)
    return status


def lines(
    *arguments: str,
    consume: Callable[[str], None],
    cwd: str | Path | None = None,
    env: ReadableMapping[str, str] | None = None,
) -> int:
    with running(arguments, cwd=cwd, env=env, capture=True) as child:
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
