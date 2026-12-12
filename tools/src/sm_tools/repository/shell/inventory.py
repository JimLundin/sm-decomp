import csv
import io
import shutil
import tempfile
from pathlib import Path
lazy from collections.abc import Mapping, Sequence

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
from sm_tools.repository.core.files import pinned, tagged, wrong_scc
from sm_tools.shell.process import run
lazy from sm_tools.repository.core.cargo_graph import Graph
lazy from sm_tools.repository.core.files import Counts, Repository

CARGO_LOCK = "Cargo.lock"
SCC_OPTIONS = FrozenList((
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


class SccRow(msgspec.Struct, frozen=True, rename="pascal"):
    language: str
    provider: str
    lines: int
    code: int
    comments: int
    blanks: int


def output(command: Sequence[str], root: Path) -> str:
    done = run(command, cwd=root)
    if done.status:
        program, *_ = command
        message = f"{program} in {root}: {done.output()}"
        raise SystemExit(message)
    return done.output()


def worktree_paths(root: Path) -> FrozenList[str]:
    root = root.resolve()
    listing = output(
        ("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"),
        root,
    )
    return FrozenList(
        path
        for path in sorted(FrozenOrderedSet(listing.split("\0")))
        if path
        and (file := root / path).parent.resolve() == file.parent
        and (file.is_symlink() or file.is_file())
    )


def scc_row(line: Mapping[str, str]) -> SccRow:
    try:
        return msgspec.convert(line, type=SccRow, strict=False)
    except msgspec.ValidationError as error:
        message = f"scc: {error}"
        raise SystemExit(message) from error


def measured(
    root: Path, scc: str, paths: Sequence[str]
) -> FrozenOrderedDict[str, tuple[str, Counts]]:
    if not paths:
        return FrozenOrderedDict()
    with tempfile.TemporaryDirectory(prefix="repository-scc.") as place:
        countable_lockfile = str(Path(place) / "cargo-lock.txt")
        arguments = tuple(
            countable_lockfile if path == CARGO_LOCK else path for path in paths
        )
        if CARGO_LOCK in paths:
            _ = Path(countable_lockfile).write_bytes(
                (root / CARGO_LOCK).read_bytes()
            )
        csv_text = output((scc, *SCC_OPTIONS, "--", *arguments), root)
    rows: list[tuple[str, tuple[str, Counts]]] = []
    for line in csv.DictReader(io.StringIO(csv_text)):
        row = scc_row(line)
        path, language = row.provider, row.language
        counts: Counts = {
            "lines": row.lines,
            "code": row.code,
            "comments": row.comments,
            "blanks": row.blanks,
        }
        rows.append((
            CARGO_LOCK if path == countable_lockfile else path,
            (
                "Other text"
                if path == countable_lockfile or language == "Unknown"
                else language,
                counts,
            ),
        ))
    return FrozenOrderedDict(rows)


def metadata(root: Path, *options: str) -> CargoMetadata:
    text = output(
        ("cargo", "metadata", "--format-version", "1", *options), root
    )
    found = metadata_of(decode_json(text, schema=MetadataPayload))
    if isinstance(found, Err):
        message = f"cargo metadata in {root}: {found.error.message}"
        raise SystemExit(message)
    return found.value


def graph(root: Path, *, locked: bool = True) -> Graph:
    host = output(("rustc", "--print", "host-tuple"), root).strip()
    options = (*(("--locked",) if locked else ()), "--filter-platform", host)
    return read_graph(
        output(("cargo", "metadata", "--format-version", "1", *options), root)
    )


def inventory(
    root: Path, scc: str, paths: Sequence[str], revision: str | None = None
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
    return {
        "revision": revision,
        "files": tagged(paths, measured(root, scc, regular), packages, tests),
        "packages": packages,
    }


def pinned_scc(root: Path) -> str:
    place = standards(root)
    if place is None:
        raise SystemExit(1)
    pin = pinned((place / "tools.env").read_text(encoding="utf-8"))
    scc = shutil.which("scc")
    version = output((scc, "--version"), root) if scc is not None else ""
    if refused := wrong_scc(version, pin):
        raise SystemExit(refused)
    return str(scc)
