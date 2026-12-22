from pathlib import PurePosixPath
from typing import Final, Literal, NewType, final
lazy from collections.abc import Iterator

from standards_rust.rules.cargo import owner
from std.collections import FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from standards_rust.rules.cargo import Package
lazy from std.collections import FrozenList, OrderedMapping, OrderedSequence

from sm_tools.core.repository.rust import holds_tests

GitRevision = NewType("GitRevision", str)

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
    path: PurePosixPath
    crate: Package | None
    role: Role
    language: str | None
    counts: Counts | None


@final
@record
class Repository:
    revision: GitRevision | None
    files: FrozenOrderedDict[PurePosixPath, File]
    packages: FrozenList[Package]


TOOLING_ROOTS: Final = FrozenOrderedSet((
    ".agents",
    ".cargo",
    ".config",
    ".github",
    "tools",
))
DATA_ROOTS: Final = FrozenOrderedSet(("movies", "scenarios"))


def is_test(file: PurePosixPath, *, test_targets: OrderedSequence[str]) -> bool:
    name = file.as_posix()
    return name in test_targets or holds_tests(name)


def is_data(top: str, *, file: PurePosixPath) -> bool:
    return top in DATA_ROOTS or "vectors" in file.parts


def is_source(file: PurePosixPath, *, crate: Package | None) -> bool:
    return (
        crate is not None
        and PurePosixPath(crate.path) / "src" in file.parents
        and file.suffix == ".rs"
    )


def role(
    file: PurePosixPath,
    *,
    crate: Package | None,
    test_targets: OrderedSequence[str],
) -> Role:
    top = next(iter(file.parts), "")
    if is_test(file, test_targets=test_targets):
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
    git_names: OrderedSequence[str],
    *,
    measurements: OrderedMapping[str, tuple[str, Counts]],
    packages: OrderedSequence[Package],
    test_targets: OrderedSequence[str],
) -> Iterator[tuple[PurePosixPath, File]]:
    for name in git_names:
        path = PurePosixPath(name)
        yield (
            path,
            file_of(
                path,
                crate=owner(path, packages=packages),
                measurement=measurements.get(name),
                test_targets=test_targets,
            ),
        )


def file_of(
    file: PurePosixPath,
    *,
    crate: Package | None,
    measurement: tuple[str, Counts] | None,
    test_targets: OrderedSequence[str],
) -> File:
    language, counts = measurement if measurement is not None else (None, None)
    return File(
        path=file,
        crate=crate,
        role=role(file, crate=crate, test_targets=test_targets),
        language=language,
        counts=counts,
    )


def wrong_scc(version: str, *, pin: str | None) -> str | None:
    *_, found = ("missing", *version.split())
    if pin is not None and found == pin:
        return None
    return (
        f"scc {found} on PATH, but the standards pin SCC={pin};"
        " install the pinned scc release"
    )
