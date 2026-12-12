from dataclasses import field
from typing import Final, Literal, final
lazy from collections.abc import Iterator, Mapping, Sequence

import msgspec
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record

type RawDependency = str | Mapping[str, object]
type Dependencies = Mapping[str, RawDependency]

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


def no_dependencies() -> Dependencies:
    return FrozenOrderedDict[str, RawDependency]()


def no_levels() -> Mapping[str, str | LintLevel]:
    return FrozenOrderedDict[str, str | LintLevel]()


@final
@record
class LintLevel:
    level: str


@final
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


@final
@record
class Lints:
    workspace: bool | None = None


def no_targets() -> Mapping[str, Scope]:
    return FrozenOrderedDict[str, Scope]()


@final
class Manifest(Scope, frozen=True, rename="kebab"):
    lints: Lints | None = None
    target: Mapping[str, Scope] = msgspec.field(default_factory=no_targets)

    def scopes(self) -> Iterator[tuple[Dependencies, str]]:
        yield from self.kinds()
        for scope in self.target.values():
            yield from scope.kinds()


@final
@record
class LintTables:
    rust: Mapping[str, str | LintLevel] = field(default_factory=no_levels)
    clippy: Mapping[str, str | LintLevel] = field(default_factory=no_levels)


@final
@record
class WorkspaceTable:
    dependencies: Dependencies = field(default_factory=no_dependencies)
    lints: LintTables = field(default_factory=LintTables)


@final
@record
class WorkspaceManifest:
    workspace: WorkspaceTable = field(default_factory=WorkspaceTable)


@final
@record
class Dependency:
    table: DependencyTable
    extra: FrozenList[str]


def dependency(raw: RawDependency) -> Dependency:
    if isinstance(raw, str):
        return Dependency(
            table=DependencyTable(version=raw), extra=FrozenList()
        )
    return Dependency(
        table=msgspec.convert(raw, DependencyTable),
        extra=FrozenList(key for key in raw if key not in TABLE_KEYS),
    )


def with_features(found: Dependency, *, features: Sequence[str]) -> Dependency:
    table = msgspec.structs.replace(found.table, features=features)
    return Dependency(table=table, extra=found.extra)


def manifest(text: str) -> Manifest:
    return msgspec.toml.decode(text, type=Manifest)


def workspace(text: str) -> WorkspaceTable:
    return msgspec.toml.decode(text, type=WorkspaceManifest).workspace


def lint_level(value: str | LintLevel) -> str:
    return value if isinstance(value, str) else value.level


@final
class Package(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    edition: str
    license: str
    publish: bool
    version: str


@final
class ExportedDependency(msgspec.Struct, frozen=True, rename="kebab"):
    default_features: bool | None = None
    features: Sequence[str] | None = None
    package: str | None = None
    version: str | None = None


type Level = Literal["allow", "expect", "warn", "deny", "forbid"]


@final
@record
class PrioritisedLint:
    level: Level
    priority: int | None = None


@final
@record
class ExportedWorkspace:
    resolver: str
    package: Package
    dependencies: Mapping[str, str | ExportedDependency]
    lints: Mapping[str, Mapping[str, Level | PrioritisedLint]]


@final
@record
class ExportedRoot:
    workspace: ExportedWorkspace


def exported_workspace(text: str) -> ExportedWorkspace:
    return msgspec.toml.decode(text, type=ExportedRoot, strict=True).workspace
