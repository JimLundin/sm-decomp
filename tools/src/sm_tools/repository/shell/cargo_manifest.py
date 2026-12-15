from collections.abc import Mapping, Sequence
from typing import Annotated, Final, TypedDict

from pydantic import Field
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decoded_toml
from std.schema import TomlValue
lazy from std.result import Result
lazy from std.schema import Malformed

from sm_tools.repository.core.cargo_manifest import (
    Dependencies,
    Dependency,
    DependencyTable,
    Lints,
    LintTables,
    Manifest,
    Scope,
    WorkspaceTable,
)


class TableRow(TypedDict, total=False, extra_items=TomlValue):
    version: str
    features: Sequence[str]
    package: str
    path: str
    git: TomlValue
    registry: TomlValue
    workspace: bool


TABLE_KEYS: Final = FrozenOrderedSet((
    "version",
    "features",
    "package",
    "path",
    "git",
    "registry",
    "registry-index",
    "workspace",
    "default-features",
))
type DependencyRows = Mapping[str, str | TableRow]


class ScopeRow(TypedDict, total=False, extra_items=TomlValue):
    dependencies: DependencyRows
    dev: Annotated[DependencyRows, Field(alias="dev-dependencies")]
    dev_dependencies: DependencyRows


class LintActivationRow(TypedDict, total=False, extra_items=TomlValue):
    workspace: bool | None


class ManifestRow(TypedDict, total=False, extra_items=TomlValue):
    dependencies: DependencyRows
    dev: Annotated[DependencyRows, Field(alias="dev-dependencies")]
    dev_dependencies: DependencyRows
    lints: LintActivationRow
    target: Mapping[str, ScopeRow]


class LintLevelRow(TypedDict, extra_items=TomlValue):
    level: str


class LintTableRow(TypedDict, total=False, extra_items=TomlValue):
    rust: Mapping[str, str | LintLevelRow]
    clippy: Mapping[str, str | LintLevelRow]


class WorkspaceRow(TypedDict, total=False, extra_items=TomlValue):
    dependencies: DependencyRows
    lints: LintTableRow


class WorkspaceManifestRow(TypedDict, total=False, extra_items=TomlValue):
    workspace: WorkspaceRow


def dependency(row: str | TableRow) -> Dependency:
    if isinstance(row, str):
        return Dependency(
            table=DependencyTable(version=row), extra=FrozenList()
        )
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
        extra=FrozenList(key for key in row if key not in TABLE_KEYS),
    )


def dependencies(rows: DependencyRows | None) -> Dependencies:
    return FrozenOrderedDict(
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
        target=FrozenOrderedDict(
            (name, target_scope(target))
            for name, target in row.get(
                "target", FrozenOrderedDict[str, ScopeRow]()
            ).items()
        ),
    )


def lint_levels(
    rows: Mapping[str, str | LintLevelRow] | None,
) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (
            name,
            found if isinstance(found, str) else found.get("level"),
        )
        for name, found in (rows or FrozenOrderedDict()).items()
    )


def workspace_of(row: WorkspaceManifestRow) -> WorkspaceTable:
    match row.get("workspace"):
        case None:
            return WorkspaceTable()
        case table:
            pass
    lints = table.get("lints", LintTableRow())
    return WorkspaceTable(
        dependencies=dependencies(table.get("dependencies")),
        lints=LintTables(
            rust=lint_levels(lints.get("rust")),
            clippy=lint_levels(lints.get("clippy")),
        ),
    )


def manifest(text: str) -> Result[Manifest, Malformed]:
    return decoded_toml(text, ManifestRow) >> manifest_of


def workspace(text: str) -> Result[WorkspaceTable, Malformed]:
    return decoded_toml(text, WorkspaceManifestRow) >> workspace_of
