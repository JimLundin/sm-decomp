import csv
import io
import json
import shutil
import tempfile
from pathlib import Path
from typing import cast
lazy from collections.abc import Sequence

from checks.core.cargo import (
    kinds,
    packages_of,
    relative,
    targets_of,
    workspace,
)
from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.core.decoded import table
from sm_tools.lane.shell.worktree import standards
from sm_tools.repository.files import pinned, tagged, wrong_scc
from sm_tools.shell.process import run
lazy from sm_tools.repository.files import Counts, Repository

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


def output(command: Sequence[str], root: Path) -> str:
    done = run(command, cwd=root)
    if done.status:
        message = f"{command[0]} in {root}: {done.output()}"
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
    for row in csv.DictReader(io.StringIO(csv_text)):
        path = row["Provider"]
        counts: Counts = {
            "lines": int(row["Lines"]),
            "code": int(row["Code"]),
            "comments": int(row["Comments"]),
            "blanks": int(row["Blanks"]),
        }
        language = row["Language"]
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


def inventory(
    root: Path, scc: str, paths: Sequence[str], revision: str | None = None
) -> Repository:
    metadata = table(
        cast(
            "object",
            json.loads(
                output(
                    (
                        "cargo",
                        "metadata",
                        "--locked",
                        "--no-deps",
                        "--format-version",
                        "1",
                    ),
                    root,
                )
            ),
        )
    )
    packages = workspace(metadata)
    tests = FrozenList(
        relative(str(target["src_path"]), str(root))
        for package in packages_of(metadata)
        for target in targets_of(package)
        if "test" in kinds(target)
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
    version = "" if scc is None else output((scc, "--version"), root)
    if refused := wrong_scc(version, pin):
        raise SystemExit(refused)
    return str(scc)
