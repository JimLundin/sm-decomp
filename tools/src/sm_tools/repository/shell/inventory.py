from csv import DictReader
from io import StringIO
from pathlib import Path, PurePosixPath
from shutil import which
from typing import Final, NotRequired, TypedDict, final

from msgspec import ValidationError, convert
from standards_rust.rules.cargo import (
    CargoDependency,
    MetadataPayload,
    PackageMetadata,
    PackagePayload,
    StandardsMetadata,
    TargetPayload,
    metadata_from,
    relative,
    workspace,
)
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decoded_json
from std.record import record
from std.result import Err, catching, raised
from std.schema import FrozenJsonValue, JsonValue
lazy from standards_rust.rules.cargo import CargoMetadata
lazy from std.collections import (
    OrderedSequence,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.lane.shell.worktree import standards
from sm_tools.repository.core.files import (
    Counts,
    GitRevision,
    Repository,
    tagged,
    wrong_scc,
)
from sm_tools.repository.shell.cargo_graph import read_graph
from sm_tools.shell.decoding import command_text, decoded
from sm_tools.shell.io import perform_io, temporary_directory
from sm_tools.shell.process import output
from sm_tools.shell.tool_pins.cli import standalone_version
lazy from sm_tools.repository.core.cargo_graph import Graph

CARGO_LOCK: Final = "Cargo.lock"
SCC_OPTIONS: Final = FrozenList((
    "--no-cocomo",
    "--by-file",
    "--format",
    "csv",
    "--no-config",
    "--count-unsupported",
    "--count-ignore",
    "--no-gitignore",
    "--count-as-pattern",
    r"re:(^|/)tools/cleanroom/scan_lexicon/[^/]+$:Other text:Plain Text",
))


@final
@record
class SccRow:
    language: str
    provider: str
    lines: int
    code: int
    comments: int
    blanks: int


SCC_COLUMNS: Final = FrozenOrderedSet((
    "Language",
    "Provider",
    "Lines",
    "Code",
    "Comments",
    "Blanks",
))


@catching(ValidationError)
def convert_scc_row(fields: ReadableMapping[str, str]) -> SccRow:
    return convert(fields, type=SccRow, strict=False)


def scc_row(line: ReadableMapping[str, str]) -> SccRow:
    fields = FrozenOrderedDict(
        (name.lower(), value)
        for name, value in line.items()
        if name in SCC_COLUMNS
    )
    found = convert_scc_row(fields)
    if isinstance(found, Err):
        message = f"scc: {found.error}"
        raise SystemExit(message) from found.error
    return raised(found)


def worktree_paths(root: Path) -> OrderedSequence[str]:
    resolved = perform_io(root.resolve)
    listed = output(
        "git",
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        cwd=str(resolved),
    )
    listing = command_text(listed, "git", root=resolved)
    return perform_io(listed_worktree_files, listing, root=resolved)


def listed_worktree_files(listing: str, *, root: Path) -> OrderedSequence[str]:
    return FrozenList(
        path
        for path in sorted(FrozenOrderedSet(listing.split("\0")))
        if path and worktree_file(root / path)
    )


def worktree_file(file: Path) -> bool:
    return file.parent.resolve() == file.parent and (
        perform_io(file.is_symlink) or perform_io(file.is_file)
    )


def measured(
    root: Path, *, scc: str, paths: ReadableSequence[str]
) -> FrozenOrderedDict[str, tuple[str, Counts]]:
    if not paths:
        return FrozenOrderedDict()
    with temporary_directory(prefix="repository-scc.") as place:
        countable_lockfile = str(Path(place) / "cargo-lock.txt")
        csv_text = scc_csv(
            root, scc=scc, paths=paths, countable_lockfile=countable_lockfile
        )
        return FrozenOrderedDict(
            scc_measurement(
                scc_row(line), countable_lockfile=countable_lockfile
            )
            for line in DictReader(StringIO(csv_text))
        )


def scc_csv(
    root: Path,
    *,
    scc: str,
    paths: ReadableSequence[str],
    countable_lockfile: str,
) -> str:
    arguments = FrozenList(
        countable_lockfile if path == CARGO_LOCK else path for path in paths
    )
    if CARGO_LOCK in paths:
        data = perform_io((root / CARGO_LOCK).read_bytes)
        _ = perform_io(Path(countable_lockfile).write_bytes, data)
    counted = output(scc, *SCC_OPTIONS, "--", *arguments, cwd=str(root))
    return command_text(counted, scc, root=root)


def scc_measurement(
    row: SccRow, *, countable_lockfile: str
) -> tuple[str, tuple[str, Counts]]:
    lockfile = row.provider == countable_lockfile
    return (
        CARGO_LOCK if lockfile else row.provider,
        (
            "Other text"
            if lockfile or row.language == "Unknown"
            else row.language,
            Counts(
                lines=row.lines,
                code=row.code,
                comments=row.comments,
                blanks=row.blanks,
            ),
        ),
    )


def cargo_metadata(root: Path, *options: str) -> str:
    metadata = output(
        "cargo", "metadata", "--format-version", "1", *options, cwd=str(root)
    )
    return command_text(metadata, "cargo", root=root)


class CargoTargetRow(TypedDict, extra_items=JsonValue):
    name: NotRequired[str | None]
    src_path: PurePosixPath
    kind: NotRequired[FrozenList[str]]


class CargoDependencyRow(TypedDict, extra_items=JsonValue):
    path: NotRequired[PurePosixPath | None]


class StandardsRow(TypedDict, extra_items=JsonValue):
    layer: NotRequired[FrozenJsonValue]


class PackageMetadataRow(TypedDict, extra_items=JsonValue):
    standards: NotRequired[StandardsRow]


class CargoPackageRow(TypedDict, extra_items=JsonValue):
    name: str
    manifest_path: PurePosixPath
    targets: NotRequired[FrozenList[CargoTargetRow]]
    dependencies: NotRequired[FrozenList[CargoDependencyRow]]
    metadata: NotRequired[PackageMetadataRow | None]
    publish: NotRequired[FrozenList[str] | None]


class CargoMetadataRow(TypedDict, extra_items=JsonValue):
    workspace_root: NotRequired[str]
    target_directory: NotRequired[str | None]
    packages: NotRequired[FrozenList[CargoPackageRow]]


def package_metadata(row: PackageMetadataRow | None) -> PackageMetadata | None:
    if row is None:
        return None
    standards = row.get("standards")
    layer = standards.get("layer") if standards else None
    return PackageMetadata(standards=StandardsMetadata(layer=layer))


def package_payload(row: CargoPackageRow) -> PackagePayload:
    return PackagePayload(
        name=row.get("name"),
        manifest_path=row.get("manifest_path"),
        targets=FrozenList(
            TargetPayload(
                name=target.get("name"),
                src_path=target.get("src_path"),
                kind=target.get("kind", FrozenList[str]()),
            )
            for target in row.get("targets", ())
        ),
        dependencies=FrozenList(
            CargoDependency(path=dependency.get("path"))
            for dependency in row.get("dependencies", ())
        ),
        metadata=package_metadata(row.get("metadata")),
        publish=row.get("publish"),
    )


def metadata(root: Path, *options: str) -> CargoMetadata:
    payload = decoded_json(cargo_metadata(root, *options), CargoMetadataRow)
    row = decoded(payload, f"cargo metadata in {root}", refusal=SystemExit)
    return metadata_from(
        MetadataPayload(
            workspace_root=row.get("workspace_root", ""),
            target_directory=row.get("target_directory"),
            packages=FrozenList(map(package_payload, row.get("packages", ()))),
        )
    )


def graph(root: Path, *, locked: bool = True) -> Graph:
    target = output("rustc", "--print", "host-tuple", cwd=str(root))
    host = command_text(target, "rustc", root=root).strip()
    options = (*(("--locked",) if locked else ()), "--filter-platform", host)
    return read_graph(cargo_metadata(root, *options))


def inventory(
    root: Path,
    *,
    scc: str,
    paths: ReadableSequence[str],
    revision: str | None = None,
) -> Repository:
    members = metadata(root, "--locked", "--no-deps")
    packages = FrozenList(workspace(members))
    tests = FrozenList(
        relative(target.source, root=str(root))
        for package in members.packages
        for target in package.targets
        if "test" in target.kinds
    )
    regular = FrozenList(
        path
        for path in paths
        if not (candidate := root / path).is_symlink() and candidate.is_file()
    )
    return Repository(
        revision=GitRevision(revision) if revision is not None else None,
        files=FrozenOrderedDict(
            tagged(
                paths,
                measurements=measured(root, scc=scc, paths=regular),
                packages=packages,
                test_targets=tests,
            )
        ),
        packages=packages,
    )


def pinned_scc(root: Path) -> str:
    place = standards(root)
    if place is None:
        raise SystemExit(1)
    pin = standalone_version(place, "SCC")
    scc = which("scc")
    if scc is None:
        refusal = wrong_scc("", pin=pin)
        raise SystemExit(refusal)
    installed = output(scc, "--version", cwd=str(root))
    version = command_text(installed, scc, root=root)
    if refused := wrong_scc(version, pin=pin):
        raise SystemExit(refused)
    return scc
