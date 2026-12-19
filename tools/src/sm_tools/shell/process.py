import sys
from io import StringIO
from pathlib import Path
from subprocess import PIPE, STDOUT, CompletedProcess, Popen, run
lazy from collections.abc import Callable
lazy from typing import IO

from std.collections import FrozenOrderedDict, ReadableMapping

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


def streamed(
    *arguments: str,
    cwd: str | Path | None = None,
    env: ReadableMapping[str, str] | None = None,
    check: bool = False,
) -> int:
    return perform_io(
        run,
        arguments,
        cwd=cwd,
        env=FrozenOrderedDict(env.items()) if env is not None else None,
        check=check,
    ).returncode


def lines(
    *arguments: str,
    consume: Callable[[str], None],
    cwd: str | Path | None = None,
    env: ReadableMapping[str, str] | None = None,
) -> int:
    with perform_io(
        Popen,
        arguments,
        cwd=cwd,
        env=FrozenOrderedDict(env.items()) if env is not None else None,
        stdout=PIPE,
        stderr=STDOUT,
        encoding="utf-8",
        errors="replace",
    ) as child:
        stdout: IO[str] | None = child.stdout
        for line in stdout or ():
            consume(line)
    return child.returncode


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
