from pathlib import PurePosixPath
from typing import Final, TypedDict
lazy from collections.abc import Iterator

from checks.base.schema import FrozenTomlValue
from std.codec import Toml
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
)
from std.result import Steps, do
from std.schema import keyed
lazy from std.schema import Malformed

from sm_tools.core.repository.cargo_manifest import (
    Dependencies,
    Dependency,
    DependencyTable,
    Lints,
    LintTables,
    Manifest,
    Scope,
    WorkspaceTable,
)


class TableRow(TypedDict, total=False, extra_items=FrozenTomlValue):
    version: str
    features: FrozenList[str]
    package: str
    path: PurePosixPath
    git: FrozenTomlValue
    registry: FrozenTomlValue
    workspace: bool


TABLE_KEYS: Final = FrozenOrderedSet(
    "version",
    "features",
    "package",
    "path",
    "git",
    "registry",
    "registry-index",
    "workspace",
    "default-features",
)
type DependencyRows = FrozenOrderedDict[str, str | TableRow]


@keyed(FrozenOrderedDict.of({"dev": "dev-dependencies"}))
class ScopeRow(TypedDict, total=False, extra_items=FrozenTomlValue):
    dependencies: DependencyRows
    dev: DependencyRows
    dev_dependencies: DependencyRows


class LintActivationRow(TypedDict, total=False, extra_items=FrozenTomlValue):
    workspace: bool | None


@keyed(FrozenOrderedDict.of({"dev": "dev-dependencies"}))
class ManifestRow(TypedDict, total=False, extra_items=FrozenTomlValue):
    dependencies: DependencyRows
    dev: DependencyRows
    dev_dependencies: DependencyRows
    lints: LintActivationRow
    target: FrozenOrderedDict[str, ScopeRow]


class LintLevelRow(TypedDict, extra_items=FrozenTomlValue):
    level: str


class LintTableRow(TypedDict, total=False, extra_items=FrozenTomlValue):
    rust: FrozenOrderedDict[str, str | LintLevelRow]
    clippy: FrozenOrderedDict[str, str | LintLevelRow]


class WorkspaceRow(TypedDict, total=False, extra_items=FrozenTomlValue):
    dependencies: DependencyRows
    lints: LintTableRow


class WorkspaceManifestRow(TypedDict, total=False, extra_items=FrozenTomlValue):
    workspace: WorkspaceRow


def dependency(row: str | TableRow) -> Dependency:
    match row:
        case str():
            return Dependency(
                table=DependencyTable(version=row), extra=FrozenList()
            )
        case _:
            pass
    table = DependencyTable(
        version=row.get("version"),
        features=row.get("features"),
        package=row.get("package"),
        path=row.get("path"),
        git=row.get("git"),
        registry=row.get("registry"),
        registry_index=row.get("registry-index"),
        workspace=row.get("workspace"),
    )
    return Dependency(
        table=table,
        extra=FrozenList.of(key for key in row if key not in TABLE_KEYS),
    )


def dependencies(rows: DependencyRows | None) -> Dependencies:
    return FrozenOrderedDict.of_pairs(
        (name, dependency(row))
        for name, row in (rows or FrozenOrderedDict()).items()
    )


def scope_of(
    normal: DependencyRows | None,
    *,
    dev: DependencyRows | None,
    dev_underscore: DependencyRows | None,
) -> Scope:
    return Scope(
        dependencies=dependencies(normal),
        dev_dependencies=dependencies(dev),
        dev_dependencies_underscore=dependencies(dev_underscore),
    )


def target_scope(row: ScopeRow) -> Scope:
    return scope_of(
        row.get("dependencies"),
        dev=row.get("dev"),
        dev_underscore=row.get("dev_dependencies"),
    )


def lint_activation(row: LintActivationRow | None) -> Lints | None:
    match row:
        case None:
            return None
        case table:
            return Lints(workspace=table.get("workspace"))


def manifest_of(row: ManifestRow) -> Manifest:
    return Manifest(
        scope=scope_of(
            row.get("dependencies"),
            dev=row.get("dev"),
            dev_underscore=row.get("dev_dependencies"),
        ),
        lints=lint_activation(row.get("lints")),
        target=FrozenOrderedDict.of_pairs(
            (name, target_scope(target))
            for name, target in row.get(
                "target", FrozenOrderedDict[str, ScopeRow]()
            ).items()
        ),
    )


def lint_levels(
    rows: OrderedMapping[str, str | LintLevelRow] | None,
) -> Iterator[tuple[str, str]]:
    return (
        (
            name,
            found if isinstance(found, str) else found.get("level"),
        )
        for name, found in (
            rows or FrozenOrderedDict[str, str | LintLevelRow]()
        ).items()
    )


def workspace_of(row: WorkspaceManifestRow) -> WorkspaceTable:
    match row.get("workspace"):
        case None:
            return WorkspaceTable()
        case table:
            pass
    lints = table.get("lints", LintTableRow())
    levels = lint_levels(lints.get("rust"))
    clippy = lint_levels(lints.get("clippy"))
    return WorkspaceTable(
        dependencies=dependencies(table.get("dependencies")),
        lints=LintTables(
            rust=FrozenOrderedDict(source=levels),
            clippy=FrozenOrderedDict(source=clippy),
        ),
    )


@do
def manifest(text: str) -> Steps[Manifest, Malformed]:
    row = yield from Toml(ManifestRow).parse(text)
    return manifest_of(row)


@do
def workspace(text: str) -> Steps[WorkspaceTable, Malformed]:
    row = yield from Toml(WorkspaceManifestRow).parse(text)
    return workspace_of(row)
