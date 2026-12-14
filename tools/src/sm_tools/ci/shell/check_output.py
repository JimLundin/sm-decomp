import sys
from collections import Counter
from dataclasses import dataclass
from pathlib import Path
lazy from collections.abc import Callable, Iterator, Mapping, Sequence

from std.decode import decoded_json
from std.result import Ok

from sm_tools.shell.process import lines


@dataclass(frozen=True, slots=True)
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


@dataclass(frozen=True, slots=True)
class Reason:
    text: str
    fix: str | None = None


@dataclass(frozen=True, slots=True)
class Log:
    log: str


@dataclass(frozen=True, slots=True)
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


def stream_checks(
    command: Sequence[str],
    *,
    cwd: Path | None = None,
    env: Mapping[str, str] | None = None,
    on_line: Callable[[str], None] | None = None,
) -> int:
    seen: set[str] = set()
    totals: Counter[tuple[str, str, str]] = Counter()

    def emit(message: str) -> None:
        if message and message not in seen:
            seen.add(message)
            _ = sys.stdout.write(f"{message}\n")
            _ = sys.stdout.flush()

    def consume(line: str) -> None:
        if on_line is not None:
            on_line(line)
        decoded = (
            decoded_json(line, schema=Record) if line.startswith("{") else None
        )
        if not isinstance(decoded, Ok):
            emit(line.rstrip())
            return
        found = decoded.value
        if found.record == "check":
            key = (found.language, found.check, found.status)
            if (
                found.status == "failed"
                and found.logged is not None
                and not totals[key]
            ):
                emit(
                    f"{found.language} {found.check}: log at {found.logged.log}"
                )
            totals[key] += 1
        for diagnostic in diagnostics(found):
            emit(diagnostic)

    status = lines(*command, cwd=cwd, env=env, consume=consume)
    for (language, check, outcome), count in sorted(totals.items()):
        _ = sys.stdout.write(f"{language} {check}: {count} {outcome}\n")
    return status
