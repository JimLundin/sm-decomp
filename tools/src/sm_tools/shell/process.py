import sys
from io import StringIO
from pathlib import Path
from subprocess import PIPE, STDOUT, CompletedProcess, Popen, run
lazy from collections.abc import Callable, Mapping
lazy from typing import IO


def timed(
    *arguments: str,
    timeout: float,
    cwd: Path | None = None,
    env: Mapping[str, str] | None = None,
) -> CompletedProcess[str]:
    return run(
        arguments,
        capture_output=True,
        text=True,
        cwd=cwd,
        env=env,
        timeout=timeout,
        check=False,
    )


def output(
    *arguments: str,
    env: Mapping[str, str] | None = None,
    cwd: str | Path | None = None,
    stdin: bytes | None = None,
    check: bool = False,
    capture_stderr: bool = True,
) -> CompletedProcess[bytes]:
    return run(
        arguments,
        input=stdin,
        stdout=PIPE,
        stderr=PIPE if capture_stderr else None,
        env=env,
        cwd=cwd,
        check=check,
    )


def streamed(
    *arguments: str,
    cwd: str | Path | None = None,
    env: Mapping[str, str] | None = None,
    check: bool = False,
) -> int:
    return run(arguments, cwd=cwd, env=env, check=check).returncode


def lines(
    *arguments: str,
    consume: Callable[[str], None],
    cwd: str | Path | None = None,
    env: Mapping[str, str] | None = None,
) -> int:
    with Popen(
        arguments,
        cwd=cwd,
        env=env,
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
    env: Mapping[str, str] | None = None,
) -> tuple[int, str]:
    with StringIO() as captured:

        def printed(line: str) -> None:
            _ = sys.stdout.write(line)
            _ = sys.stdout.flush()
            _ = captured.write(line)

        status = lines(*arguments, cwd=cwd, env=env, consume=printed)
        return status, captured.getvalue()
