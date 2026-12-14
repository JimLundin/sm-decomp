from pathlib import PurePosixPath
from re import MULTILINE, compile
from typing import Final, Literal, final
lazy from collections.abc import Mapping, Sequence

from standards_rust.rules.cargo import owner
from std.collections import FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from standards_rust.rules.cargo import Package
lazy from std.collections import FrozenList

from sm_tools.repository.core.rust import holds_tests

PIN: Final = compile(r"^SCC=(\S+)$", MULTILINE)

type Role = Literal["src", "test", "doc", "data", "tooling"]


@final
@record
class Counts:
    lines: int
    code: int
    comments: int
    blanks: int


@final
@record
class File:
    path: str
    crate: Package | None
    role: Role
    language: str | None
    counts: Counts | None


@final
@record
class Repository:
    revision: str | None
    files: FrozenOrderedDict[str, File]
    packages: FrozenList[Package]


TOOLING_ROOTS: Final = FrozenOrderedSet((
    ".agents",
    ".cargo",
    ".config",
    ".github",
    "tools",
))
DATA_ROOTS: Final = FrozenOrderedSet(("movies", "scenarios"))


def is_test(path: str, *, test_targets: Sequence[str]) -> bool:
    return path in test_targets or holds_tests(PurePosixPath(path).as_posix())


def is_data(top: str, *, file: PurePosixPath) -> bool:
    return top in DATA_ROOTS or "vectors" in file.parts


def is_source(file: PurePosixPath, *, crate: Package | None) -> bool:
    return (
        crate is not None
        and PurePosixPath(crate.path, "src") in file.parents
        and file.suffix == ".rs"
    )


def role(
    path: str, *, crate: Package | None, test_targets: Sequence[str]
) -> Role:
    file = PurePosixPath(path)
    top = next(iter(file.parts), "")
    if is_test(path, test_targets=test_targets):
        return "test"
    if file.suffix == ".md":
        return "doc"
    if is_data(top, file=file):
        return "data"
    if top in TOOLING_ROOTS:
        return "tooling"
    if is_source(file, crate=crate):
        return "src"
    return "data"


def tagged(
    paths: Sequence[str],
    *,
    measurements: Mapping[str, tuple[str, Counts]],
    packages: Sequence[Package],
    test_targets: Sequence[str],
) -> FrozenOrderedDict[str, File]:
    return FrozenOrderedDict(
        (
            path,
            file_of(
                path,
                crate=owner(path, packages=packages),
                measurement=measurements.get(path),
                test_targets=test_targets,
            ),
        )
        for path in paths
    )


def file_of(
    path: str,
    *,
    crate: Package | None,
    measurement: tuple[str, Counts] | None,
    test_targets: Sequence[str],
) -> File:
    language, counts = measurement if measurement is not None else (None, None)
    return File(
        path=path,
        crate=crate,
        role=role(path, crate=crate, test_targets=test_targets),
        language=language,
        counts=counts,
    )


def pinned(tools_env: str) -> str | None:
    found = PIN.search(tools_env)
    return found.group(1) if found else None


def wrong_scc(version: str, *, pin: str | None) -> str | None:
    *_, found = ("missing", *version.split())
    if pin is not None and found == pin:
        return None
    return (
        f"scc {found} on PATH, but the standards pin SCC={pin};"
        " install the pin as BUILDING says"
    )
