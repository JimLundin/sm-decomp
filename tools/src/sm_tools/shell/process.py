import subprocess
import sys
from io import StringIO
from pathlib import Path
from subprocess import CompletedProcess
lazy from collections.abc import Callable, Mapping
lazy from typing import IO


def timed(
    *arguments: str,
    timeout: float,
    cwd: Path | None = None,
    env: Mapping[str, str] | None = None,
) -> CompletedProcess[str]:
    return subprocess.run(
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
    return subprocess.run(
        arguments,
        input=stdin,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE if capture_stderr else None,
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
    return subprocess.run(arguments, cwd=cwd, env=env, check=check).returncode


def lines(
    *arguments: str,
    consume: Callable[[str], None],
    cwd: str | Path | None = None,
    env: Mapping[str, str] | None = None,
) -> int:
    with subprocess.Popen(
        arguments,
        cwd=cwd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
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
