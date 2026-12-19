import sys
from functools import reduce
from pathlib import Path, PurePosixPath
from subprocess import PIPE, STDOUT, Popen
from typing import NotRequired, TypedDict, final
lazy from collections.abc import Callable, Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decoded_json
from std.record import record
from std.result import Ok
from std.schema import JsonValue
lazy from std.collections import ReadableMapping, ReadableSequence

from sm_tools.shell.io import perform_io


class Finding(TypedDict, extra_items=JsonValue):
    rule: str
    message: str
    path: NotRequired[PurePosixPath | None]
    line: NotRequired[int | None]


def finding_text(found: Finding) -> str:
    path, line = found.get("path"), found.get("line")
    location = f"{path}:{line}" if path and line else path
    prefix = f"{location}: " if location else ""
    return f"{prefix}[{found.get('rule')}] {found.get('message')}"


class Reason(TypedDict, extra_items=JsonValue):
    text: str
    fix: NotRequired[str | None]


class Log(TypedDict, extra_items=JsonValue):
    log: str


class Record(TypedDict, extra_items=JsonValue):
    record: str
    language: NotRequired[str]
    check: NotRequired[str]
    status: NotRequired[str]
    logged: NotRequired[Log | None]
    reason: NotRequired[Reason | None]
    findings: NotRequired[FrozenList[Finding]]
    errors: NotRequired[FrozenList[str]]


def diagnostics(found: Record) -> Iterator[str]:
    yield from found.get("errors", ())
    if reason := found.get("reason"):
        yield reason.get("text")
        if fix := reason.get("fix"):
            yield f"fix: {fix}"
    yield from map(finding_text, found.get("findings", ()))


@final
@record
class Check:
    language: str
    name: str
    outcome: str


def record_of(line: str) -> Record | None:
    if not line.startswith("{"):
        return None
    match decoded_json(line, Record):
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
        if found.get("record") != "check":
            return self
        key = Check(
            language=found.get("language", ""),
            name=found.get("check", ""),
            outcome=found.get("status", ""),
        )
        count = self.totals.get(key, 0)
        reported = Report(
            seen=self.seen,
            totals=self.totals | FrozenOrderedDict(((key, count + 1),)),
        )
        if (
            count == 0
            and key.outcome == "failed"
            and (logged := found.get("logged"))
        ):
            return reported.emit(
                f"{key.language} {key.name}: log at {logged.get('log')}"
            )
        return reported


def counts(key: Check) -> tuple[tuple[str, str], str]:
    return (key.language, key.name), key.outcome


def stream_checks(
    command: ReadableSequence[str],
    *,
    cwd: Path | None = None,
    env: ReadableMapping[str, str] | None = None,
    on_line: Callable[[str], None] | None = None,
) -> int:
    def consume(report: Report, line: str) -> Report:
        if on_line is not None:
            on_line(line)
        found = record_of(line)
        if found is None:
            return report.emit(line.rstrip())
        return reduce(Report.emit, diagnostics(found), report.measured(found))

    with perform_io(
        Popen,
        FrozenList(command),
        cwd=cwd,
        env=FrozenOrderedDict(env.items()) if env is not None else None,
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
