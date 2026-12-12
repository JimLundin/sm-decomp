import subprocess
from contextlib import contextmanager
from subprocess import DEVNULL, PIPE, CompletedProcess, Popen
from typing import Final, final
lazy from collections.abc import Generator, Mapping, Sequence
lazy from pathlib import Path

from std.record import record

IDENTITY: Final = (
    "-c",
    "user.name=sm-tools",
    "-c",
    "user.email=sm-tools@sm-decomp.invalid",
)


@final
@record
class Finished:
    status: int
    stdout: bytes
    stderr: bytes

    def output(self) -> str:
        chosen = self.stderr if self.status else self.stdout
        return chosen.decode("utf-8", errors="replace")


class CommandError(Exception):
    def __init__(self, command: Sequence[str], status: int) -> None:
        shown = ", ".join(map(repr, command))
        super().__init__(f"command [{shown}] exited {status}")


def run(
    command: Sequence[str],
    *,
    cwd: Path | None = None,
    environment: Mapping[str, str] | None = None,
    stdin: bytes | None = None,
    capture_stderr: bool = True,
) -> Finished:
    done = subprocess.run(
        command,
        cwd=cwd,
        env=environment,
        input=stdin,
        stdout=PIPE,
        stderr=PIPE if capture_stderr else None,
        check=False,
    )
    return Finished(
        status=done.returncode, stdout=done.stdout, stderr=done.stderr or b""
    )


def checked(
    command: Sequence[str],
    *,
    cwd: Path | None = None,
    stdin: bytes | None = None,
    capture_stderr: bool = True,
) -> bytes:
    done = run(command, cwd=cwd, stdin=stdin, capture_stderr=capture_stderr)
    if done.status:
        raise CommandError(command, done.status)
    return done.stdout


def git(directory: str, *arguments: str) -> CompletedProcess[str]:
    return subprocess.run(
        ("git", "-C", directory, *IDENTITY, *arguments),
        capture_output=True,
        text=True,
        check=False,
    )


def logged(command: Sequence[str], *, log: Path) -> int:
    with log.open("wb") as output:
        return subprocess.run(command, stdout=output, check=False).returncode


def inherited(command: Sequence[str]) -> int:
    return subprocess.run(command, check=False).returncode


def redirected(
    command: Sequence[str], *, stdin: Path, stdout: Path, log: Path
) -> int:
    with (
        stdin.open("rb") as source,
        stdout.open("wb") as output,
        log.open("wb") as errors,
    ):
        return subprocess.run(
            command, stdin=source, stdout=output, stderr=errors, check=False
        ).returncode


@contextmanager
def running(command: Sequence[str], *, log: Path) -> Generator[None]:
    with log.open("wb") as errors:
        child = Popen(command, stdin=DEVNULL, stderr=errors)
    try:
        yield
    finally:
        child.kill()
        _ = child.wait()
