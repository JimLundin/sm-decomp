from csv import DictReader
from io import StringIO
from pathlib import Path, PurePosixPath
from typing import Final, final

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
from std.record import record
from std.result import Err, catching, raised
lazy from standards_rust.rules.cargo import CargoMetadata
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.repository.files import (
    Counts,
    GitRevision,
    Repository,
    tagged,
    wrong_scc,
)
from sm_tools.shell.application.decoding import command_text
from sm_tools.shell.application.io import (
    file_task,
    is_file,
    read_bytes,
    resolved,
    temporary_directory,
)
from sm_tools.shell.application.process import installed_program, output
from sm_tools.shell.application.repository.cargo_graph import (
    manifest_path,
    read_graph,
    read_metadata,
)
from sm_tools.shell.interfaces.lane.worktree import standards
from sm_tools.shell.interfaces.tool_pins.cli import standalone_version
lazy from sm_tools.core.repository.cargo_graph import Graph
lazy from sm_tools.shell.application.repository.cargo_graph import (
    CargoPackageRow,
    PackageMetadataRow,
)

CARGO_LOCK: Final = "Cargo.lock"
SCC_OPTIONS: Final = FrozenList(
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
)


@final
@record
class SccRow:
    language: str
    provider: str
    lines: int
    code: int
    comments: int
    blanks: int


SCC_COLUMNS: Final = FrozenOrderedSet(
    "Language",
    "Provider",
    "Lines",
    "Code",
    "Comments",
    "Blanks",
)


@catching(ValidationError)
def convert_scc_row(fields: OrderedMapping[str, str]) -> SccRow:
    return convert(fields, type=SccRow, strict=False)


def scc_row(line: OrderedMapping[str, str]) -> SccRow:
    fields = FrozenOrderedDict.of_pairs(
        (name.lower(), value)
        for name, value in line.items()
        if name in SCC_COLUMNS
    )
    match found := convert_scc_row(fields):
        case Err():
            message = f"scc: {found.error}"
            raise SystemExit(message) from found.error
        case _:
            return raised(found)


def worktree_paths(root: Path) -> OrderedSequence[str]:
    resolved = file_task(root.resolve)
    listed = output(
        "git",
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        cwd=resolved,
    )
    listing = command_text(listed, "git", root=resolved)
    return file_task(listed_worktree_files, listing, root=resolved)


def listed_worktree_files(listing: str, *, root: Path) -> OrderedSequence[str]:
    listed = FrozenOrderedSet.of(listing.split("\0"))
    return FrozenList.of(
        path for path in sorted(listed) if path and worktree_file(root / path)
    )


def worktree_file(file: Path) -> bool:
    return resolved(file.parent) == file.parent and (
        file_task(file.is_symlink) or is_file(file)
    )


def measured(
    root: Path,
    *,
    scc: str,
    git_names: OrderedSequence[str],
) -> FrozenOrderedDict[str, tuple[str, Counts]]:
    if not git_names:
        return FrozenOrderedDict()
    with temporary_directory(prefix="repository-scc.") as place:
        countable_lockfile = str(Path(place) / "cargo-lock.txt")
        csv_text = scc_csv(
            root,
            scc=scc,
            git_names=git_names,
            countable_lockfile=countable_lockfile,
        )
        rows = (
            scc_row(FrozenOrderedDict.of(line))
            for line in DictReader(StringIO(csv_text))
        )
        return FrozenOrderedDict.of_pairs(
            scc_measurement(
                row,
                countable_lockfile=countable_lockfile,
            )
            for row in rows
        )


def scc_csv(
    root: Path,
    *,
    scc: str,
    git_names: OrderedSequence[str],
    countable_lockfile: str,
) -> str:
    arguments = FrozenList.of(
        countable_lockfile if path == CARGO_LOCK else path for path in git_names
    )
    if CARGO_LOCK in git_names:
        data = read_bytes(root / CARGO_LOCK)
        _ = file_task(Path(countable_lockfile).write_bytes, data)
    counted = output(scc, *SCC_OPTIONS, "--", *arguments, cwd=root)
    return command_text(counted, scc, root=root)


def scc_measurement(
    row: SccRow,
    *,
    countable_lockfile: str,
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
        "cargo", "metadata", "--format-version", "1", *options, cwd=root
    )
    return command_text(metadata, "cargo", root=root)


def package_metadata(row: PackageMetadataRow | None) -> PackageMetadata | None:
    if row is None:
        return None
    standards = row.get("standards")
    layer = standards.get("layer") if standards else None
    return PackageMetadata(standards=StandardsMetadata(layer=layer))


def package_payload(row: CargoPackageRow) -> PackagePayload:
    return PackagePayload(
        name=row.get("name"),
        manifest_path=PurePosixPath(manifest_path(row)),
        targets=FrozenList.of(
            TargetPayload(
                name=target.get("name"),
                src_path=target.get("src_path"),
                kind=target.get("kind", FrozenList[str]()),
            )
            for target in row.get("targets", ())
        ),
        dependencies=FrozenList.of(
            CargoDependency(path=dependency.get("path"))
            for dependency in row.get("dependencies", ())
        ),
        metadata=package_metadata(row.get("metadata")),
        publish=row.get("publish"),
    )


def metadata(root: Path, *options: str) -> CargoMetadata:
    row = read_metadata(
        cargo_metadata(root, *options),
        origin=f"cargo metadata in {root}",
        refusal=SystemExit,
    )
    packages = map(package_payload, row.get("packages", ()))
    return metadata_from(
        MetadataPayload(
            workspace_root=row.get("workspace_root", ""),
            target_directory=row.get("target_directory"),
            packages=FrozenList.of(packages),
        )
    )


def graph(root: Path, *, locked: bool = True) -> Graph:
    target = output("rustc", "--print", "host-tuple", cwd=root)
    host = command_text(target, "rustc", root=root).strip()
    options = (*(("--locked",) if locked else ()), "--filter-platform", host)
    return read_graph(cargo_metadata(root, *options))


def inventory(
    root: Path,
    *,
    scc: str,
    git_names: OrderedSequence[str],
    revision: str | None = None,
) -> Repository:
    members = metadata(root, "--locked", "--no-deps")
    packages = FrozenList.of(workspace(members))
    tests = FrozenList.of(
        relative(target.source, root=PurePosixPath(root)).as_posix()
        for package in members.packages
        for target in package.targets
        if "test" in target.kinds
    )
    regular = FrozenList.of(
        path
        for path in git_names
        if not file_task((candidate := root / path).is_symlink)
        and is_file(candidate)
    )
    measurements = measured(root, scc=scc, git_names=regular)
    return Repository(
        revision=GitRevision(revision) if revision is not None else None,
        files=FrozenOrderedDict(
            source=tagged(
                git_names,
                measurements=measurements,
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
    scc = installed_program("scc")
    if scc is None:
        refusal = wrong_scc("", pin=pin)
        raise SystemExit(refusal)
    installed = output(scc, "--version", cwd=root)
    version = command_text(installed, scc, root=root)
    if refused := wrong_scc(version, pin=pin):
        raise SystemExit(refused)
    return scc
