from functools import reduce
from pathlib import Path
from subprocess import PIPE, STDOUT, CompletedProcess
from typing import Unpack
lazy from collections.abc import Callable

from std.collections import FrozenList
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.shell.infrastructure import programs
lazy from sm_tools.shell.infrastructure.programs import ProcessOptions


def installed_program(
    name: str,
    *,
    search_path: str | None = None,
) -> str | None:
    return programs.installed(name, search_path=search_path)


def python_script(driver: Path, *arguments: str) -> int:
    return streamed(programs.interpreter(), str(driver), *arguments)


def foreground(
    arguments: OrderedSequence[str],
    *,
    timeout: float | None = None,
    check: bool = False,
    **options: Unpack[ProcessOptions],
) -> CompletedProcess[str]:
    with programs.running(arguments, **options) as child:
        stdout, stderr = child.communicate(timeout=timeout)
        result = CompletedProcess(child.args, child.wait(), stdout, stderr)
        if check:
            result.check_returncode()
        return result


def timed(
    *arguments: str,
    timeout: float,
    cwd: Path | None = None,
    env: OrderedMapping[str, str] | None = None,
) -> CompletedProcess[str]:
    return foreground(
        FrozenList.of(arguments),
        stdout=PIPE,
        stderr=PIPE,
        cwd=cwd,
        env=env,
        timeout=timeout,
    )


def output(
    *arguments: str,
    env: OrderedMapping[str, str] | None = None,
    cwd: Path | None = None,
    stdin: bytes | None = None,
    check: bool = False,
    capture_stderr: bool = True,
) -> CompletedProcess[bytes]:
    done = programs.captured(
        FrozenList.of(arguments),
        env=env,
        cwd=cwd,
        stdin=stdin,
        capture_stderr=capture_stderr,
    )
    result = CompletedProcess(
        arguments,
        done.status,
        done.stdout,
        done.stderr if capture_stderr else None,
    )
    if check:
        result.check_returncode()
    return result


def streamed(
    *arguments: str,
    cwd: Path | None = None,
    env: OrderedMapping[str, str] | None = None,
    check: bool = False,
) -> int:
    return foreground(
        FrozenList.of(arguments), cwd=cwd, env=env, check=check
    ).returncode


def folded_lines[T](
    command: OrderedSequence[str],
    *,
    initial: T,
    consume: Callable[[T, str], T],
    cwd: Path | None = None,
    env: OrderedMapping[str, str] | None = None,
) -> tuple[T, int]:
    with programs.running(
        command, cwd=cwd, env=env, stdout=PIPE, stderr=STDOUT, errors="replace"
    ) as child:
        result = reduce(consume, child.stdout or (), initial)
        return result, child.wait()


def lines(
    *arguments: str,
    consume: Callable[[str], None],
    cwd: Path | None = None,
    env: OrderedMapping[str, str] | None = None,
) -> int:
    def accept(_: None, line: str) -> None:
        consume(line)

    _, status = folded_lines(
        FrozenList.of(arguments), initial=None, consume=accept, cwd=cwd, env=env
    )
    return status
