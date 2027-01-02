import os
import sys
from importlib.resources import as_file, files
from pathlib import Path, PurePosixPath
from shutil import copytree
from typing import Final, Literal, TypedDict, final
lazy from collections.abc import Iterator

from standards_rust.languages.resolved import NIGHTLY, PACKAGE
from std.codec import JsonValue
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.consumers import tallied
from std.record import record
from std.result import Err, catching
lazy from std.collections import OrderedSequence, OrderedSet

from sm_tools.core.ci.crate_rules import Finding
from sm_tools.core.engine_runner import CargoPackageId
from sm_tools.shell.application.decoding import (
    command_text,
    decoded,
    json_bytes,
)
from sm_tools.shell.application.io import (
    current_directory,
    file_task,
    read_bytes,
    temporary_directory,
)
from sm_tools.shell.application.process import output, streamed
from sm_tools.shell.application.repository.cargo_graph import read_metadata
from sm_tools.shell.interfaces.console import measured
from sm_tools.shell.interfaces.repository.inventory import cargo_metadata

DRIVER: Final = "standards-rust-driver"
BOUNDARIES: Final = "^(checked-variant|integer-wrapper-range|required-fixture|file-read-error|try-from-fallback)$"
REVIEW: Final = FrozenOrderedSet(
    "tuple-arguments",
    "construct-expr-index",
    "model-split-choice",
    "model-parallel-sequences",
    "model-optional-cases",
    "model-text-identity",
    "model-quantity-limits",
    "model-derived-field",
)
RULES: Final = FrozenOrderedSet(
    "bool-storage",
    "numeric-choice",
    "serde-bool-codec",
    "checked-vector-escape",
    "cloned-wire-vector",
    "domain-arithmetic",
    "duplicate-fixture-enum",
    "filter-map-conversion",
    "keyed-table",
    "narrow-zip-counter",
    "partial-byte-record",
    "redundant-option-default",
)
VISITOR: Final = (
    "::deserialize::__FieldVisitor as serde::de::Visitor<'de>>::visit_bool"
)
SERIALIZER: Final = (
    "<&mut encode::Encoder as serde::Serializer>::serialize_bool"
)


class Site(TypedDict, extra_items=JsonValue):
    path: PurePosixPath
    line: int


class Diagnostic(TypedDict, extra_items=JsonValue):
    site: Site
    rule: str
    owner: str
    message: str


class Report(TypedDict, extra_items=JsonValue):
    schema: Literal[2]
    source: PurePosixPath
    manifest: PurePosixPath
    profile: Literal["build", "test"]
    features: FrozenList[str]
    findings: FrozenList[Diagnostic]


class Record(TypedDict, extra_items=JsonValue):
    reason: str


class Source(TypedDict, extra_items=JsonValue):
    src_path: PurePosixPath


class Profile(TypedDict, extra_items=JsonValue):
    test: bool


class Artifact(TypedDict, extra_items=JsonValue):
    package_id: CargoPackageId
    manifest_path: PurePosixPath
    target: Source
    profile: Profile
    features: FrozenList[str]


@final
@record
class Target:
    source: PurePosixPath
    manifest: PurePosixPath
    profile: str
    features: FrozenList[str]


def targets(lines: bytes, *, members: OrderedSet[str]) -> Iterator[Target]:
    for line in lines.splitlines():
        if (
            decoded(json_bytes(line, Record), "Cargo").get("reason")
            != "compiler-artifact"
        ):
            continue
        built = decoded(json_bytes(line, Artifact), "Cargo artifact")
        if built.get("package_id") not in members:
            continue
        target = built.get("target")
        profile = built.get("profile")
        features = built.get("features")
        yield Target(
            source=target.get("src_path"),
            manifest=built.get("manifest_path"),
            profile="test" if profile.get("test") else "build",
            features=FrozenList.of(sorted(features)),
        )


def clean_source(path: PurePosixPath) -> bool:
    return (
        path.is_relative_to("crates/clean")
        and "src" in path.parts
        and "tests" not in path.parts
        and not path.name.endswith("tests.rs")
    )


def enforced(rule: str, path: PurePosixPath) -> bool:
    match rule:
        case "canonical-unordered" | "positional-omission" | "checkpoint-tag":
            return "src" in path.parts
        case "zip-pairs-by-position":
            return clean_source(path)
        case "construct-expr-cast":
            return any(
                path.is_relative_to(area)
                for area in (
                    "crates/clean",
                    "crates/data",
                    "crates/game",
                    "crates/import",
                )
            )
        case _:
            return rule in RULES


def detail(row: Diagnostic, path: PurePosixPath) -> str | None:
    rule = row.get("rule")
    if rule != "inventory-boolean-parameter":
        return row.get("message") if enforced(rule, path) else None
    owner = row.get("owner")
    if owner.endswith(VISITOR) or (
        path == PurePosixPath("crates/canonical/src/encode.rs")
        and owner == SERIALIZER
    ):
        return None
    return f"{owner} takes {row.get('message')}. Name the cases selected by this argument"


def findings(
    reports: OrderedSequence[Report],
    *,
    root: Path,
) -> Iterator[Finding]:
    diagnostics = (row for report in reports for row in report.get("findings"))
    for row in diagnostics:
        site = row.get("site")
        path = site.get("path").relative_to(root)
        message = detail(row, path)
        if message is not None:
            yield Finding(
                path=path,
                line=site.get("line"),
                rule=row.get("rule"),
                detail=message,
            )


def review_applies(rule: str, path: PurePosixPath) -> bool:
    match rule:
        case "tuple-arguments" if path.is_relative_to("crates/game/src"):
            return "tests" not in path.parts and not path.name.endswith(
                "tests.rs"
            )
        case "model-optional-guard" | "model-optional-order":
            return True
        case "model-encoded-field":
            return path.is_relative_to("crates/clean")
        case "model-test-sequence":
            return path.is_relative_to("crates/clean") and not clean_source(
                path
            )
        case _:
            return rule in REVIEW and clean_source(path)


def review_sites(
    reports: OrderedSequence[Report],
    *,
    root: Path,
) -> Iterator[str]:
    diagnostics = (row for report in reports for row in report.get("findings"))
    for row in diagnostics:
        rule = row.get("rule")
        site = row.get("site")
        path = site.get("path").relative_to(root)
        if not review_applies(rule, path):
            continue
        yield f"{rule}: {path}:{site.get('line')}: {row.get('owner')}"


def rust_config(scratch: Path) -> Path:
    with as_file(files(PACKAGE) / "config") as source:
        return file_task(copytree, source, scratch / "config")


def driver(root: Path, *, config: Path) -> Path:
    sysroot = output("rustc", f"+{NIGHTLY}", "--print", "sysroot")
    library = Path(command_text(sysroot, "rustc", root=root).strip()) / "lib"
    tools = root / "target" / DRIVER
    installed = output(
        "cargo",
        f"+{NIGHTLY}",
        "install",
        "--debug",
        "--path",
        str(config / "resolved"),
        "--root",
        str(tools),
        DRIVER,
        env=FrozenOrderedDict.of({
            **os.environ,
            "RUSTC_WRAPPER": "",
            "CARGO_ENCODED_RUSTFLAGS": f"-L\x1f{library}\x1f-C\x1flink-arg=-Wl,-rpath,{library}",
        }),
    )
    _ = command_text(installed, "Standards compiler driver", root=root)
    return tools / "bin" / DRIVER


def reports_at(directory: Path) -> Iterator[Report]:
    for path in file_task(sorted, file_task(directory.glob, "*.json")):
        data = read_bytes(path)
        yield decoded(json_bytes(data, Report), path.name)


def reported_target(row: Report) -> Target:
    features = row.get("features")
    return Target(
        source=row.get("source"),
        manifest=row.get("manifest"),
        profile=row.get("profile"),
        features=FrozenList.of(sorted(features)),
    )


def check_coverage(
    lines: bytes,
    *,
    members: OrderedSet[str],
    reports: OrderedSequence[Report],
) -> None:
    expected = tallied().reduced(targets(lines, members=members))
    emitted = tallied().reduced(map(reported_target, reports))
    if not expected or emitted != expected:
        message = (
            "Standards compiler reports do not cover the Cargo targets exactly"
        )
        raise ValueError(message)


@catching(ValueError, OSError)
def inspect(root: Path, *, scratch: Path) -> FrozenList[Report]:
    config = rust_config(scratch)
    if streamed(
        "ast-grep",
        "scan",
        "--config",
        str(config / "rules/sgconfig.yml"),
        "--filter",
        BOUNDARIES,
        "--report-style",
        "short",
        "crates",
        cwd=root,
    ):
        message = "Rust construction and fixture checks failed"
        raise ValueError(message)
    workspace = read_metadata(cargo_metadata(root, "--locked", "--no-deps"))
    members: FrozenOrderedSet[str] = FrozenOrderedSet.of(
        workspace.get("workspace_members", ())
    )
    build = scratch / "target"
    done = output(
        "cargo",
        f"+{NIGHTLY}",
        "check",
        "--locked",
        "--workspace",
        "--all-targets",
        "--keep-going",
        "--message-format=json-render-diagnostics",
        "--target-dir",
        str(build),
        cwd=root,
        env=FrozenOrderedDict.of({
            **os.environ,
            "RUSTC_WRAPPER": str(driver(root, config=config)),
            "RUSTC_WORKSPACE_WRAPPER": "",
            "CARGO_INCREMENTAL": "0",
            "CARGO_BUILD_BUILD_DIR": str(build / "build"),
            "STANDARDS_RUST_REPORT": str(scratch),
            "STANDARDS_RUST_INVENTORY": "1",
        }),
    )
    if done.returncode:
        _ = command_text(done, "cargo check", root=root)
    reports = FrozenList.of(reports_at(scratch))
    check_coverage(done.stdout, members=members, reports=reports)
    return reports


def priority(site: str) -> tuple[int, str]:
    if site.startswith("model-optional-guard:"):
        return (0, site)
    if site.startswith("model-optional-order:"):
        return (2, site)
    return (1, site)


def named_cases() -> int:
    root = current_directory()
    with (
        measured("ci named-cases"),
        temporary_directory(prefix="sm-cases-") as scratch,
    ):
        result = inspect(root, scratch=scratch)
    match result:
        case Err():
            _ = sys.stderr.write(f"named-cases: {result.error}\n")
            return 2
        case _:
            pass
    found = sorted(
        FrozenOrderedSet.of(
            item.text() for item in findings(result.value, root=root)
        )
    )
    candidates = review_sites(result.value, root=root)
    reviews = sorted(FrozenOrderedSet.of(candidates), key=priority)
    _ = sys.stdout.writelines(f"review: {site}\n" for site in reviews)
    _ = sys.stderr.writelines(f"{message}\n" for message in found)
    _ = sys.stdout.write(
        f"named-cases: {len(result.value)} targets, {len(found)} findings\n"
    )
    return 1 if found else 0
