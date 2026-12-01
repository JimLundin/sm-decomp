import re
from pathlib import PurePosixPath
from typing import Literal, TypedDict
lazy from collections.abc import Mapping, Sequence

from checks.core.cargo import owner
from ordered import FrozenOrderedDict
lazy from checks.core.cargo import Package
lazy from ordered import FrozenList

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


def role(path: str, crate: Package | None, test_targets: Sequence[str]) -> Role:
    file = PurePosixPath(path)
    if (
        path in test_targets
        or "tests" in file.parts[:-1]
        or file.name == "tests.rs"
        or file.name.endswith("_tests.rs")
    ):
        return "test"
    if file.suffix == ".md":
        return "doc"
    if file.parts[0] in {"movies", "scenarios"} or "vectors" in file.parts:
        return "data"
    if file.parts[0] in {
        ".agents",
        ".cargo",
        ".config",
        ".github",
        "tools",
    } or (crate is not None and crate.path == "crates/tools"):
        return "tooling"
    if (
        crate is not None
        and PurePosixPath(crate.path, "src") in file.parents
        and file.suffix == ".rs"
    ):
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
    words = version.split()
    found = words[-1] if words else "missing"
    if pin is not None and found == pin:
        return None
    return (
        f"scc {found} on PATH, but the standards pin SCC={pin};"
        " install the pin as BUILDING says"
    )
