import re
from pathlib import PurePosixPath
from typing import Literal, TypedDict
lazy from collections.abc import Mapping, Sequence

from ordered.types import FrozenOrderedDict, FrozenOrderedSet
from standards_rust.rules.cargo import owner
lazy from ordered.types import FrozenList
lazy from standards_rust.rules.cargo import Package

PIN = re.compile(r"^SCC=(\S+)$", re.MULTILINE)

type Role = Literal["src", "test", "doc", "data", "tooling"]


class Counts(TypedDict):
    lines: int
    code: int
    comments: int
    blanks: int


class File(TypedDict):
    path: str
    crate: Package | None
    role: Role
    language: str | None
    counts: Counts | None


class Repository(TypedDict):
    revision: str | None
    files: FrozenOrderedDict[str, File]
    packages: FrozenList[Package]


TOOLING_ROOTS = FrozenOrderedSet((
    ".agents",
    ".cargo",
    ".config",
    ".github",
    "tools",
))
DATA_ROOTS = FrozenOrderedSet(("movies", "scenarios"))


def is_test(
    path: str, file: PurePosixPath, test_targets: Sequence[str]
) -> bool:
    return (
        path in test_targets
        or "tests" in file.parts[:-1]
        or file.name == "tests.rs"
        or file.name.endswith("_tests.rs")
    )


def is_data(top: str, file: PurePosixPath) -> bool:
    return top in DATA_ROOTS or "vectors" in file.parts


def is_tooling(top: str, crate: Package | None) -> bool:
    return top in TOOLING_ROOTS or (
        crate is not None and crate.path == "crates/tools"
    )


def is_source(file: PurePosixPath, crate: Package | None) -> bool:
    return (
        crate is not None
        and PurePosixPath(crate.path, "src") in file.parents
        and file.suffix == ".rs"
    )


def role(path: str, crate: Package | None, test_targets: Sequence[str]) -> Role:
    file = PurePosixPath(path)
    top = next(iter(file.parts), "")
    if is_test(path, file, test_targets):
        return "test"
    if file.suffix == ".md":
        return "doc"
    if is_data(top, file):
        return "data"
    if is_tooling(top, crate):
        return "tooling"
    if is_source(file, crate):
        return "src"
    return "data"


def tagged(
    paths: Sequence[str],
    measurements: Mapping[str, tuple[str, Counts]],
    packages: Sequence[Package],
    test_targets: Sequence[str],
) -> FrozenOrderedDict[str, File]:
    rows: list[tuple[str, File]] = []
    for path in paths:
        crate = owner(path, packages)
        language, counts = measurements.get(path, (None, None))
        rows.append((
            path,
            {
                "path": path,
                "crate": crate,
                "role": role(path, crate, test_targets),
                "language": language,
                "counts": counts,
            },
        ))
    return FrozenOrderedDict(rows)


def pinned(tools_env: str) -> str | None:
    found = PIN.search(tools_env)
    return found.group(1) if found else None


def wrong_scc(version: str, pin: str | None) -> str | None:
    *_, found = ["missing", *version.split()]
    if pin is not None and found == pin:
        return None
    return (
        f"scc {found} on PATH, but the standards pin SCC={pin};"
        " install the pin as BUILDING says"
    )
