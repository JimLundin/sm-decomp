import sys
from functools import reduce
from pathlib import Path
from subprocess import PIPE, STDOUT, Popen
from typing import final
lazy from collections.abc import Callable, Iterator, Mapping, Sequence

from std.collections import FrozenOrderedDict, FrozenOrderedSet
from std.decode import decoded_json
from std.record import record
from std.result import Ok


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


@final
@record
class Report:
    seen: FrozenOrderedSet[str] = FrozenOrderedSet()
    totals: FrozenOrderedDict[Check, int] = FrozenOrderedDict()

    def emit(self, message: str) -> Report:
        if not message or message in self.seen:
            return self
        _ = sys.stdout.write(f"{message}\n")
        _ = sys.stdout.flush()
        return Report(
            seen=self.seen | FrozenOrderedSet((message,)), totals=self.totals
        )

    def measured(self, found: Record) -> Report:
        if found.record != "check":
            return self
        key = Check(
            language=found.language, name=found.check, outcome=found.status
        )
        count = self.totals.get(key, 0)
        reported = Report(
            seen=self.seen,
            totals=self.totals | FrozenOrderedDict(((key, count + 1),)),
        )
        if count == 0 and found.status == "failed" and found.logged is not None:
            return reported.emit(
                f"{found.language} {found.check}: log at {found.logged.log}"
            )
        return reported


def counts(key: Check) -> tuple[tuple[str, str], str]:
    return (key.language, key.name), key.outcome


def stream_checks(
    command: Sequence[str],
    *,
    cwd: Path | None = None,
    env: Mapping[str, str] | None = None,
    on_line: Callable[[str], None] | None = None,
) -> int:
    def consume(report: Report, line: str) -> Report:
        if on_line is not None:
            on_line(line)
        found = record_of(line)
        if found is None:
            return report.emit(line.rstrip())
        return reduce(Report.emit, diagnostics(found), report.measured(found))

    with Popen(
        command,
        cwd=cwd,
        env=env,
        stdout=PIPE,
        stderr=STDOUT,
        encoding="utf-8",
        errors="replace",
    ) as child:
        report = reduce(consume, child.stdout or (), Report())
    for key in sorted(report.totals, key=counts):
        _ = sys.stdout.write(
            f"{key.language} {key.name}: {report.totals.get(key, 0)} {key.outcome}\n"
        )
    return child.returncode
