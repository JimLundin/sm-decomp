import sys
from collections import Counter
from pathlib import Path
from typing import final
lazy from collections.abc import Callable, Iterator, Mapping, Sequence

from std.collections import FrozenOrderedSet
from std.decode import decoded_json
from std.record import record
from std.result import Ok

from sm_tools.shell.process import lines


@final
@record
class Finding:
    rule: str
    message: str
    path: str | None = None
    line: int | None = None

    def text(self) -> str:
        location = (
            f"{self.path}:{self.line}" if self.path and self.line else self.path
        )
        prefix = f"{location}: " if location else ""
        return f"{prefix}[{self.rule}] {self.message}"


@final
@record
class Reason:
    text: str
    fix: str | None = None


@final
@record
class Log:
    log: str


@final
@record
class Record:
    record: str
    language: str = ""
    check: str = ""
    status: str = ""
    logged: Log | None = None
    reason: Reason | None = None
    findings: Sequence[Finding] = ()
    errors: Sequence[str] = ()


def diagnostics(found: Record) -> Iterator[str]:
    yield from found.errors
    if found.reason is not None:
        yield found.reason.text
        if found.reason.fix:
            yield f"fix: {found.reason.fix}"
    for finding in found.findings:
        yield finding.text()


@final
@record
class Check:
    language: str
    name: str
    outcome: str


def record_of(line: str) -> Record | None:
    if not line.startswith("{"):
        return None
    match decoded_json(line, schema=Record):
        case Ok(found):
            return found
        case _:
            return None


def measure(found: Record, totals: Counter[Check]) -> str:
    if found.record != "check":
        return ""
    key = Check(language=found.language, name=found.check, outcome=found.status)
    first = totals.get(key, 0) == 0
    totals.update((key,))
    if first and found.status == "failed" and found.logged is not None:
        return f"{found.language} {found.check}: log at {found.logged.log}"
    return ""


def counts(key: Check) -> tuple[str, str, str]:
    return key.language, key.name, key.outcome


def stream_checks(
    command: Sequence[str],
    *,
    cwd: Path | None = None,
    env: Mapping[str, str] | None = None,
    on_line: Callable[[str], None] | None = None,
) -> int:
    seen = FrozenOrderedSet[str]()
    totals = Counter[Check]()

    def emit(message: str) -> None:
        nonlocal seen
        if message and message not in seen:
            seen = seen | FrozenOrderedSet((message,))
            _ = sys.stdout.write(f"{message}\n")
            _ = sys.stdout.flush()

    def consume(line: str) -> None:
        if on_line is not None:
            on_line(line)
        found = record_of(line)
        if found is None:
            emit(line.rstrip())
            return
        emit(measure(found, totals))
        for diagnostic in diagnostics(found):
            emit(diagnostic)

    status = lines(*command, cwd=cwd, env=env, consume=consume)
    for key in sorted(totals, key=counts):
        _ = sys.stdout.write(
            f"{key.language} {key.name}: {totals.get(key, 0)} {key.outcome}\n"
        )
    return status
