import sys
from pathlib import Path, PurePosixPath
from typing import Literal, NotRequired, TypedDict, final
lazy from collections.abc import Callable, Iterator

from std.codec import Json, JsonValue
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import amend, record, to
from std.result import Ok
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.shell.application.process import folded_lines
from sm_tools.shell.interfaces.ci import measurements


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
    match Json(Record).parse(line):
        case Ok(found):
            return found
        case _:
            return None


type AuditState = Literal["pending", "checked", "complete", "failed"]


def audit_line(state: AuditState, line: str) -> AuditState:
    found = record_of(line)
    if found is None:
        _ = sys.stderr.write(line)
        return state
    _ = sys.stdout.write(line)
    _ = sys.stderr.writelines(f"{error}\n" for error in found.get("errors", ()))
    match state, found:
        case "pending", {
            "record": "check",
            "language": "rust",
            "check": "rules",
            "findings": findings,
        }:
            _ = sys.stderr.write(f"Rust source findings: {len(findings)}\n")
            return (
                "checked"
                if not findings and found.get("status") == "passed"
                else "failed"
            )
        case "checked", {"record": "run", "status": "passed", "errors": ()}:
            return "complete"
        case _:
            return "failed"


def rust_audit(
    command: OrderedSequence[str],
    *,
    cwd: Path,
    env: OrderedMapping[str, str],
) -> int:
    initial: AuditState = "pending"
    state, status = folded_lines(
        command, initial=initial, consume=audit_line, cwd=cwd, env=env
    )
    if status == 0 and state != "complete":
        _ = sys.stderr.write(
            "Missing or inconsistent Rust source audit result\n"
        )
        return 2
    return status


@final
@record
class Report:
    seen: FrozenOrderedSet[str] = FrozenOrderedSet()
    dependencies: FrozenList[str] = FrozenList()
    totals: FrozenOrderedDict[Check, int] = FrozenOrderedDict()

    def emit(self, *messages: str) -> Report:
        fresh = FrozenOrderedSet.of(
            message
            for message in messages
            if message and message not in self.seen
        )
        if not fresh:
            return self
        _ = sys.stdout.writelines(f"{message}\n" for message in fresh)
        _ = sys.stdout.flush()
        return amend(self, to(Report, seen=self.seen | fresh))

    def measured(self, found: Record) -> Report:
        if found.get("record") != "check":
            return self
        key = Check(
            language=found.get("language", ""),
            name=found.get("check", ""),
            outcome=found.get("status", ""),
        )
        count = self.totals.get(key, 0)
        reported = amend(
            self,
            to(
                Report,
                totals=self.totals | FrozenOrderedDict((key, count + 1)),
            ),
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
    command: OrderedSequence[str],
    *,
    cwd: Path | None = None,
    env: OrderedMapping[str, str] | None = None,
    on_line: Callable[[str], None] | None = None,
    measure: bool = False,
) -> int:
    def consume(report: Report, line: str) -> Report:
        if on_line is not None:
            on_line(line)
        if measure and measurements.dependency(line):
            return amend(
                report,
                to(Report, dependencies=FrozenList(*report.dependencies, line)),
            )
        found = record_of(line)
        if found is None:
            return report.emit(line.rstrip())
        return report.measured(found).emit(*diagnostics(found))

    home = env.get("HOME") if measure and env else None
    sample = measurements.begin(Path(home)) if home else None
    report, status = folded_lines(
        command, cwd=cwd, env=env, initial=Report(), consume=consume
    )
    if measure and status == 0:
        measurements.dependency_summary(report.dependencies)
        match sample:
            case Ok(value):
                passed = FrozenOrderedDict.of_pairs(
                    (f"{key.language} {key.name}", count)
                    for key, count in report.totals.items()
                    if key.outcome == "passed"
                )
                _ = measurements.summarize(value, passed)
            case _:
                pass
    for key in sorted(report.totals, key=counts):
        _ = sys.stdout.write(
            f"{key.language} {key.name}: {report.totals.get(key, 0)} {key.outcome}\n"
        )
    return status
