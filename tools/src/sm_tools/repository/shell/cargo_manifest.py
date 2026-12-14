from collections.abc import Mapping, Sequence
from typing import TypedDict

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

TableRow = TypedDict(
    "TableRow",
    {
        "version": str,
        "features": Sequence[str],
        "package": str,
        "path": str,
        "git": TomlValue,
        "registry": TomlValue,
        "registry-index": TomlValue,
        "workspace": bool,
    },
    total=False,
    extra_items=TomlValue,
)
TABLE_KEYS = FrozenOrderedSet((*TableRow.__optional_keys__, "default-features"))
type DependencyRows = Mapping[str, str | TableRow]
ScopeRow = TypedDict(
    "ScopeRow",
    {
        "dependencies": DependencyRows,
        "dev-dependencies": DependencyRows,
        "dev_dependencies": DependencyRows,
    },
    total=False,
)


class ManifestRow(ScopeRow, total=False):
    lints: Lints
    target: Mapping[str, ScopeRow]


class WorkspaceRow(TypedDict, total=False):
    dependencies: DependencyRows
    lints: LintTables


class WorkspaceManifestRow(TypedDict, total=False):
    workspace: WorkspaceRow


def dependency(row: str | TableRow) -> Dependency:
    if isinstance(row, str):
        return Dependency(DependencyTable(version=row), FrozenList())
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
        table, FrozenList(key for key in row if key not in TABLE_KEYS)
    )


def dependencies(rows: DependencyRows | None) -> Dependencies:
    return FrozenOrderedDict(
        (name, dependency(row)) for name, row in (rows or {}).items()
    )


def scoped(row: ScopeRow) -> dict[str, Dependencies]:
    return {
        "dependencies": dependencies(row.get("dependencies")),
        "dev_dependencies": dependencies(row.get("dev-dependencies")),
        "dev_dependencies_underscore": dependencies(
            row.get("dev_dependencies")
        ),
    }


def manifest_of(row: ManifestRow) -> Manifest:
    return Manifest(
        **scoped(row),
        lints=row.get("lints"),
        target=FrozenOrderedDict(
            (name, Scope(**scoped(target)))
            for name, target in row.get("target", {}).items()
        ),
    )


def workspace_of(row: WorkspaceManifestRow) -> WorkspaceTable:
    table = row.get("workspace", {})
    return WorkspaceTable(
        dependencies=dependencies(table.get("dependencies")),
        lints=table.get("lints", LintTables()),
    )


def manifest(text: str) -> Result[Manifest, Malformed]:
    return decoded_toml(text, schema=ManifestRow) >> manifest_of


def workspace(text: str) -> Result[WorkspaceTable, Malformed]:
    return decoded_toml(text, schema=WorkspaceManifestRow) >> workspace_of
