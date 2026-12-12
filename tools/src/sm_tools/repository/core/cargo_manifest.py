from dataclasses import dataclass
from typing import Literal
lazy from collections.abc import Iterator, Mapping, Sequence

import msgspec
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

type RawDependency = str | Mapping[str, object]
type Dependencies = Mapping[str, RawDependency]

TABLE_KEYS = FrozenOrderedSet((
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


def no_dependencies() -> Dependencies:
    return FrozenOrderedDict[str, RawDependency]()


def no_levels() -> Mapping[str, str | LintLevel]:
    return FrozenOrderedDict[str, str | LintLevel]()


class LintLevel(msgspec.Struct, frozen=True):
    level: str


class DependencyTable(msgspec.Struct, frozen=True, rename="kebab"):
    version: str | None = None
    features: Sequence[str] | None = None
    package: str | None = None
    path: str | None = None
    git: object = None
    registry: object = None
    registry_index: object = None
    workspace: bool | None = None


class Scope(msgspec.Struct, frozen=True, rename="kebab"):
    dependencies: Dependencies = msgspec.field(default_factory=no_dependencies)
    dev_dependencies: Dependencies = msgspec.field(
        default_factory=no_dependencies
    )
    dev_dependencies_underscore: Dependencies = msgspec.field(
        default_factory=no_dependencies, name="dev_dependencies"
    )

    def kinds(self) -> Iterator[tuple[Dependencies, str]]:
        yield self.dependencies, "normal"
        yield self.dev_dependencies, "dev"
        yield self.dev_dependencies_underscore, "dev"


class Lints(msgspec.Struct, frozen=True):
    workspace: bool | None = None


def no_targets() -> Mapping[str, Scope]:
    return FrozenOrderedDict[str, Scope]()


class Manifest(Scope, frozen=True, rename="kebab"):
    lints: Lints | None = None
    target: Mapping[str, Scope] = msgspec.field(default_factory=no_targets)

    def scopes(self) -> Iterator[tuple[Dependencies, str]]:
        yield from self.kinds()
        for scope in self.target.values():
            yield from scope.kinds()


class LintTables(msgspec.Struct, frozen=True):
    rust: Mapping[str, str | LintLevel] = msgspec.field(
        default_factory=no_levels
    )
    clippy: Mapping[str, str | LintLevel] = msgspec.field(
        default_factory=no_levels
    )


class WorkspaceTable(msgspec.Struct, frozen=True):
    dependencies: Dependencies = msgspec.field(default_factory=no_dependencies)
    lints: LintTables = msgspec.field(default_factory=LintTables)


class WorkspaceManifest(msgspec.Struct, frozen=True):
    workspace: WorkspaceTable = msgspec.field(default_factory=WorkspaceTable)


@dataclass(frozen=True, slots=True)
class Dependency:
    table: DependencyTable
    extra: FrozenList[str]


def dependency(raw: RawDependency) -> Dependency:
    if isinstance(raw, str):
        return Dependency(DependencyTable(version=raw), FrozenList())
    return Dependency(
        msgspec.convert(raw, DependencyTable),
        FrozenList(key for key in raw if key not in TABLE_KEYS),
    )


def with_features(found: Dependency, features: Sequence[str]) -> Dependency:
    table = msgspec.structs.replace(found.table, features=features)
    return Dependency(table, found.extra)


def manifest(text: str) -> Manifest:
    return msgspec.toml.decode(text, type=Manifest)


def workspace(text: str) -> WorkspaceTable:
    return msgspec.toml.decode(text, type=WorkspaceManifest).workspace


def lint_level(value: str | LintLevel) -> str:
    return value if isinstance(value, str) else value.level


class Package(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    edition: str
    license: str
    publish: bool
    version: str


class ExportedDependency(msgspec.Struct, frozen=True, rename="kebab"):
    default_features: bool | None = None
    features: Sequence[str] | None = None
    package: str | None = None
    version: str | None = None


type Level = Literal["allow", "expect", "warn", "deny", "forbid"]


class PrioritisedLint(msgspec.Struct, frozen=True):
    level: Level
    priority: int | None = None


class ExportedWorkspace(msgspec.Struct, frozen=True):
    resolver: str
    package: Package
    dependencies: Mapping[str, str | ExportedDependency]
    lints: Mapping[str, Mapping[str, Level | PrioritisedLint]]


class ExportedRoot(msgspec.Struct, frozen=True):
    workspace: ExportedWorkspace


def exported_workspace(text: str) -> ExportedWorkspace:
    return msgspec.toml.decode(text, type=ExportedRoot, strict=True).workspace
