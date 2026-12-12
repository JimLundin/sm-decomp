import csv
import io
import shutil
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Annotated
lazy from collections.abc import Mapping, Sequence

from pydantic import BeforeValidator, ConfigDict, with_config
from pydantic.alias_generators import to_pascal
from standards_rust.gates.rust import read_metadata
from standards_rust.rules.cargo import relative, workspace
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import validated
lazy from standards_rust.rules.cargo import CargoMetadata

from sm_tools.lane.shell.worktree import standards
from sm_tools.repository.core.files import pinned, tagged, wrong_scc
from sm_tools.repository.shell.cargo_graph import read_graph
from sm_tools.shell.decoding import decoded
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


type Count = Annotated[int, BeforeValidator(int)]


@with_config(ConfigDict(alias_generator=to_pascal))
@dataclass(frozen=True, slots=True)
class SccRow:
    language: str
    provider: str
    lines: Count
    code: Count
    comments: Count
    blanks: Count


def scc_row(line: Mapping[str, str]) -> SccRow:
    return decoded(validated(line, schema=SccRow), "scc")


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
    return read_metadata(
        output(("cargo", "metadata", "--format-version", "1", *options), root)
    )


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
        relative(target.source, str(root))
        for package in members.packages
        for target in package.targets
        if "test" in target.kinds and target.source is not None
    )
    regular = FrozenList(
        path
        for path in paths
        if not (candidate := root / path).is_symlink() and candidate.is_file()
    )
    return {
        "revision": revision,
        "files": tagged(paths, measured(root, scc, regular), packages, tests),
        "packages": FrozenList(packages),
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
