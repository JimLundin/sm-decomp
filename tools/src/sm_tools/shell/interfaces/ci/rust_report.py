import sys
from itertools import batched
from pathlib import Path, PurePosixPath
from typing import Final, Literal, TypedDict, final
lazy from collections.abc import Callable, Iterator

from std.codec import JsonValue
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.rust_comparison import (
    Finding,
    compare_findings,
    render_comparison,
    render_summary,
)
from sm_tools.core.ci.steps import checks_command
from sm_tools.shell.application.decoding import decoded, json_bytes
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    read_text,
    resolved,
    write_text,
)
from sm_tools.shell.application.lane.pyproject import standards_revision
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.ci.check_output import record_of
lazy from sm_tools.core.ci.rust_comparison import Findings

PROBE: Final = PurePosixPath("crates/app/tests/audit_controls.rs")
CONTROL: Final = """type AuditByte = u8;

#[test]
fn check_conversion() {
    let value = AuditByte::try_from(256_u16).unwrap_or_default();
    assert_eq!(value, 0);
}
"""
EXPECTED: Final = FrozenOrderedSet(
    ("construct-item-type", 1),
    ("discarded-result-error", 5),
)


class Occurrence(TypedDict, extra_items=JsonValue):
    path: PurePosixPath
    line: int | None
    rule: str
    message: str


class Rules(TypedDict, extra_items=JsonValue):
    record: Literal["check"]
    language: Literal["rust"]
    check: Literal["rules"]
    scope: Literal["."]
    status: Literal["failed"]
    reason: None
    findings: FrozenList[Occurrence]


class Run(TypedDict, extra_items=JsonValue):
    record: Literal["run"]
    status: Literal["failed"]
    errors: FrozenList[str]


@final
@record
class Snapshot:
    findings: Findings
    sources: FrozenOrderedDict[PurePosixPath, FrozenList[str]]


def occurrence(row: Occurrence) -> Finding:
    path = row.get("path")
    match path.parts:
        case ("crates", "clean", owner, *_) | ("crates", owner, *_):
            crate = owner
        case _:
            crate = "."
    match row.get("line"):
        case None:
            message = (
                f"Cannot locate Rust audit finding {row.get('rule')} in {path}"
            )
            raise SystemExit(message)
        case line:
            if path.is_absolute() or ".." in path.parts or path.suffix != ".rs":
                message = "Invalid Rust audit path"
                raise SystemExit(message)
            return Finding(
                path=path,
                line=line,
                rule=row.get("rule"),
                message=row.get("message"),
                crate=crate,
            )


def audit_failure(status: int, lines: OrderedSequence[bytes]) -> str:
    message = (
        f"Rust audit exited with status {status} and returned {len(lines)} "
        f"output {'line' if len(lines) == 1 else 'lines'}. "
        "Expected status 1 and two records for the controlled scan."
    )
    match status, lines:
        case 2, [line]:
            failure = record_of(line.decode(errors="replace"))
            if failure and failure.get("record") == "run":
                return " ".join((message, *failure.get("errors", ())))
        case _:
            pass
    return message


def audit_findings(data: bytes, status: int) -> Findings:
    lines = FrozenList.of(data.splitlines())
    match status, lines:
        case 1, [check, terminal]:
            rules = decoded(
                json_bytes(check, Rules), "Rust rules", refusal=SystemExit
            )
            run = decoded(
                json_bytes(terminal, Run), "Rust run", refusal=SystemExit
            )
        case _:
            raise SystemExit(audit_failure(status, lines))
    if run.get("errors") or rules.get("errors"):
        message = "Rust audit reported tool errors"
        raise SystemExit(message)
    rows = rules.get("findings")
    controls = FrozenOrderedSet.of(
        (row.get("rule"), row.get("line"))
        for row in rows
        if row.get("path") == PROBE
    )
    if not all(control in controls for control in EXPECTED):
        message = "Rust syntax or compiler control missing from the audit"
        raise SystemExit(message)
    return FrozenList.of(
        occurrence(row) for row in rows if row.get("path") != PROBE
    )


def source_lines(checkout: Path, name: PurePosixPath) -> FrozenList[str]:
    path = resolved(checkout / name, strict=True)
    if not path.is_relative_to(checkout):
        message = "Rust source is outside the isolated checkout"
        raise SystemExit(message)
    return FrozenList.of(read_text(path).removesuffix("\n").split("\n"))


def scan_snapshot(
    checkout: Path,
    *,
    standards: str,
    environment: OrderedMapping[str, str],
) -> Snapshot:
    probe = checkout / PROBE
    if resolved(probe) != probe or file_task(probe.exists):
        message = "Rust audit control path is already in use"
        raise SystemExit(message)
    ensure_directory(probe.parent)
    write_text(probe, CONTROL)
    _ = output("git", "add", "--", str(PROBE), cwd=checkout, check=True)
    revision = commit("HEAD", cwd=checkout)
    _ = sys.stderr.write(f"Auditing Rust sources at {revision}\n")
    result = output(
        *checks_command(standards, "run", "--static", "."),
        cwd=checkout,
        env=environment,
        capture_stderr=False,
    )
    findings = audit_findings(result.stdout, result.returncode)
    names = FrozenOrderedSet.of(finding.path for finding in findings)
    sources = FrozenOrderedDict.of_pairs(
        (name, source_lines(checkout, name)) for name in names
    )
    if any(not 1 <= f.line <= len(sources.get(f.path, ())) for f in findings):
        message = "Rust diagnostic has no corresponding source line"
        raise SystemExit(message)
    return Snapshot(findings=findings, sources=sources)


def renamed_files(
    base: str,
    head: str,
) -> Iterator[tuple[PurePosixPath, PurePosixPath]]:
    changes = output(
        "git",
        "diff",
        "--name-status",
        "-z",
        "--find-renames",
        "--diff-filter=R",
        base,
        head,
        "--",
        check=True,
    )
    fields = changes.stdout.decode().split("\0")
    return (
        (PurePosixPath(old), PurePosixPath(new))
        for _, old, new in batched(fields[:-1], 3, strict=True)
    )


def commit(revision: str, *, cwd: Path | None = None) -> str:
    result = output(
        "git",
        "rev-parse",
        "--verify",
        "--end-of-options",
        f"{revision}^{{commit}}",
        cwd=cwd,
        check=True,
    )
    return result.stdout.decode().strip()


def compare_revisions(
    base: str,
    *,
    report: Path,
    standards: str,
    scan: Callable[[str, str], Snapshot],
) -> int:
    before = commit(base)
    after = commit("HEAD")
    pin = commit("HEAD", cwd=Path(standards))
    if (
        not standards
        or pin != standards_revision(Path("pyproject.toml"))
        or output(
            "git",
            "status",
            "--porcelain",
            "--untracked-files=no",
            cwd=Path(standards),
            check=True,
        ).stdout
    ):
        message = "Use the pinned Standards checkout for both audits"
        raise SystemExit(message)
    if output(
        "git", "diff", "--quiet", before, after, "--", "rust-toolchain.toml"
    ).returncode:
        message = "Rust compiler pin changed. Compare both trees with one pin."
        raise SystemExit(message)
    old = scan(standards, before)
    new = scan(standards, after)
    renames = FrozenOrderedDict(source=renamed_files(before, after))
    result = compare_findings(
        old.findings,
        new.findings,
        base_sources=old.sources,
        head_sources=new.sources,
        renames=renames,
    )
    revisions = f"Base `{before}` · Head `{after}` · Standards `{pin}`\n\n"
    write_text(report, revisions + render_comparison(result))
    _ = sys.stdout.write(revisions + render_summary(result))
    return 0
