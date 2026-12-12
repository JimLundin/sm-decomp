from csv import DictReader
from io import StringIO
from pathlib import Path
from shutil import which
from tempfile import TemporaryDirectory
from typing import Final, final
lazy from collections.abc import Sequence

import msgspec
from standards_rust.rules.cargo import (
    MetadataPayload,
    metadata_of,
    relative,
    workspace,
)
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decode_json
from std.result import Err
lazy from standards_rust.rules.cargo import CargoMetadata

from sm_tools.lane.shell.worktree import standards
from sm_tools.repository.core.cargo_graph import read_graph
from sm_tools.repository.core.files import (
    Counts,
    Repository,
    pinned,
    tagged,
    wrong_scc,
)
from sm_tools.shell.process import run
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
class SccRow(msgspec.Struct, frozen=True, rename="pascal"):
    language: str
    provider: str
    lines: int
    code: int
    comments: int
    blanks: int


class IncompleteGraphError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def output(command: Sequence[str], *, root: Path) -> str:
    done = run(command, cwd=root)
    if done.status:
        program, *_ = command
        message = f"{program} in {root}: {done.output()}"
        raise SystemExit(message)
    return done.output()


def is_plain_file(path: str, *, root: Path) -> bool:
    file = root / path
    return file.parent.resolve() == file.parent and (
        file.is_symlink() or file.is_file()
    )


def worktree_paths(root: Path) -> FrozenList[str]:
    resolved = root.resolve()
    listing = output(
        ("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"),
        root=resolved,
    )
    return FrozenList(
        path
        for path in sorted(FrozenOrderedSet(listing.split("\0")))
        if path and is_plain_file(path, root=resolved)
    )


def measured_row(
    row: SccRow, *, countable_lockfile: str
) -> tuple[str, tuple[str, Counts]]:
    path, language = row.provider, row.language
    counts = Counts(
        lines=row.lines, code=row.code, comments=row.comments, blanks=row.blanks
    )
    return (
        CARGO_LOCK if path == countable_lockfile else path,
        (
            "Other text"
            if path == countable_lockfile or language == "Unknown"
            else language,
            counts,
        ),
    )


def measured(
    root: Path, *, scc: str, paths: Sequence[str]
) -> FrozenOrderedDict[str, tuple[str, Counts]]:
    if not paths:
        return FrozenOrderedDict()
    with TemporaryDirectory(prefix="repository-scc.") as place:
        countable_lockfile = str(Path(place) / "cargo-lock.txt")
        arguments = FrozenList(
            countable_lockfile if path == CARGO_LOCK else path for path in paths
        )
        if CARGO_LOCK in paths:
            _ = Path(countable_lockfile).write_bytes(
                (root / CARGO_LOCK).read_bytes()
            )
        csv_text = output((scc, *SCC_OPTIONS, "--", *arguments), root=root)
    return FrozenOrderedDict(
        measured_row(
            msgspec.convert(line, type=SccRow, strict=False),
            countable_lockfile=countable_lockfile,
        )
        for line in DictReader(StringIO(csv_text))
    )


def metadata(root: Path, *options: str) -> CargoMetadata:
    text = output(
        ("cargo", "metadata", "--format-version", "1", *options), root=root
    )
    found = metadata_of(decode_json(text, schema=MetadataPayload))
    if isinstance(found, Err):
        message = f"cargo metadata in {root}: {found.error.message}"
        raise SystemExit(message)
    return found.value


def decoded_graph(source: str) -> Graph:
    found = read_graph(source)
    if isinstance(found, Err):
        raise IncompleteGraphError(found.error)
    return found.value


def graph(root: Path, *, locked: bool = True) -> Graph:
    host = output(("rustc", "--print", "host-tuple"), root=root).strip()
    options = (*(("--locked",) if locked else ()), "--filter-platform", host)
    return decoded_graph(
        output(
            ("cargo", "metadata", "--format-version", "1", *options), root=root
        )
    )


def inventory(
    root: Path, *, scc: str, paths: Sequence[str], revision: str | None = None
) -> Repository:
    members = metadata(root, "--locked", "--no-deps")
    packages = workspace(members)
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
        revision=revision,
        files=tagged(
            paths,
            measurements=measured(root, scc=scc, paths=regular),
            packages=packages,
            test_targets=tests,
        ),
        packages=packages,
    )


def pinned_scc(root: Path) -> str:
    place = standards(root)
    if place is None:
        raise SystemExit(1)
    pin = pinned((place / "tools.env").read_text(encoding="utf-8"))
    scc = which("scc")
    version = output((scc, "--version"), root=root) if scc is not None else ""
    if refused := wrong_scc(version, pin=pin):
        raise SystemExit(refused)
    return str(scc)
