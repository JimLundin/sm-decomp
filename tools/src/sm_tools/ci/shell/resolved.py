"""Apply the Standards compiler's named-case checks to each Cargo target."""

import os
import sys
from pathlib import Path, PurePosixPath
from typing import Final, Literal, TypedDict
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedSet, tally
from std.result import Err, catching
from std.schema import JsonValue

from sm_tools.ci.core.crate_rules import Finding
from sm_tools.repository.shell.cargo_graph import read_metadata
from sm_tools.repository.shell.inventory import cargo_metadata
from sm_tools.shell.decoding import command_text, decoded, json_bytes
from sm_tools.shell.io import file_task, temporary_directory
from sm_tools.shell.process import measured, output

NIGHTLY: Final = "nightly-2026-11-25"
STANDARDS: Final = "https://github.com/orchestra-dev/standards"
REVISION: Final = "9ba8af46bfb6f33951fcbd611cd3ab323183bd76"
DRIVER: Final = "standards-rust-driver"
RULES: Final = FrozenOrderedSet((
    "bool-storage",
    "numeric-choice",
    "serde-bool-codec",
))
VISITOR: Final = (
    "::deserialize::__FieldVisitor as serde::de::Visitor<'de>>::visit_bool"
)
SERIALIZER: Final = (
    "<&'e mut encode::Encoder<'o> as serde::Serializer>::serialize_bool"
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
    package_id: str
    manifest_path: PurePosixPath
    target: Source
    profile: Profile
    features: FrozenList[str]


type Target = tuple[PurePosixPath, PurePosixPath, str, FrozenList[str]]


def targets(
    lines: bytes, *, members: FrozenOrderedSet[str]
) -> Iterator[Target]:
    for line in lines.splitlines():
        if (
            decoded(json_bytes(line, Record), "Cargo").get("reason")
            != "compiler-artifact"
        ):
            continue
        built = decoded(json_bytes(line, Artifact), "Cargo artifact")
        if built.get("package_id") in members:
            yield (
                built.get("target").get("src_path"),
                built.get("manifest_path"),
                "test" if built.get("profile").get("test") else "build",
                FrozenList(sorted(built.get("features"))),
            )


def findings(reports: FrozenList[Report], *, root: Path) -> Iterator[Finding]:
    for report in reports:
        for row in report.get("findings"):
            site = row.get("site")
            rule = row.get("rule")
            owner = row.get("owner")
            path = site.get("path").relative_to(root)
            message = row.get("message")
            if rule == "inventory-boolean-parameter":
                if owner.endswith(VISITOR) or (
                    path == PurePosixPath("crates/canonical/src/encode.rs")
                    and owner == SERIALIZER
                ):
                    continue
                message = f"{owner} takes {message}. Name the cases selected by this argument"
            elif rule not in RULES:
                continue
            yield Finding(
                path=path, line=site.get("line"), rule=rule, detail=message
            )


def driver(root: Path) -> Path:
    sysroot = output("rustc", f"+{NIGHTLY}", "--print", "sysroot")
    library = Path(command_text(sysroot, "rustc", root=root).strip()) / "lib"
    tools = root / "target" / DRIVER
    installed = output(
        "cargo",
        f"+{NIGHTLY}",
        "install",
        "--debug",
        "--git",
        STANDARDS,
        "--rev",
        REVISION,
        "--root",
        tools,
        DRIVER,
        env={
            **os.environ,
            "RUSTC_WRAPPER": "",
            "CARGO_ENCODED_RUSTFLAGS": f"-L\x1f{library}\x1f-C\x1flink-arg=-Wl,-rpath,{library}",
        },
    )
    _ = command_text(installed, "Standards compiler driver", root=root)
    return tools / "bin" / DRIVER


def reports_at(directory: Path) -> FrozenList[Report]:
    return FrozenList(
        decoded(json_bytes(path.read_bytes(), Report), path.name)
        for path in directory.glob("*.json")
    )


def check_coverage(
    lines: bytes, *, members: FrozenOrderedSet[str], reports: FrozenList[Report]
) -> None:
    expected = tally(targets(lines, members=members))
    emitted = tally(
        (
            row.get("source"),
            row.get("manifest"),
            row.get("profile"),
            FrozenList(sorted(row.get("features"))),
        )
        for row in reports
    )
    if not expected or emitted != expected:
        message = (
            "Standards compiler reports do not cover the Cargo targets exactly"
        )
        raise ValueError(message)


@catching(ValueError, OSError)
def inspect(root: Path, *, scratch: Path) -> FrozenList[Report]:
    workspace = read_metadata(cargo_metadata(root, "--locked", "--no-deps"))
    members = FrozenOrderedSet[str](workspace.get("workspace_members", ()))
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
        build,
        cwd=root,
        env={
            **os.environ,
            "RUSTC_WRAPPER": str(driver(root)),
            "RUSTC_WORKSPACE_WRAPPER": "",
            "CARGO_INCREMENTAL": "0",
            "CARGO_BUILD_BUILD_DIR": str(build / "build"),
            "STANDARDS_RUST_REPORT": str(scratch),
            "STANDARDS_RUST_INVENTORY": "1",
        },
    )
    if done.returncode:
        _ = command_text(done, "cargo check", root=root)
    reports = file_task(reports_at, scratch)
    check_coverage(done.stdout, members=members, reports=reports)
    return reports


def named_cases() -> int:
    root = Path.cwd()
    with (
        measured("ci named-cases"),
        temporary_directory(prefix="sm-cases-") as scratch,
    ):
        result = inspect(root, scratch=scratch)
    if isinstance(result, Err):
        _ = sys.stderr.write(f"named-cases: {result.error}\n")
        return 2
    found = sorted(
        FrozenOrderedSet(
            item.text() for item in findings(result.value, root=root)
        )
    )
    _ = sys.stderr.writelines(f"{message}\n" for message in found)
    _ = sys.stdout.write(
        f"named-cases: {len(result.value)} targets, {len(found)} findings\n"
    )
    return 1 if found else 0
