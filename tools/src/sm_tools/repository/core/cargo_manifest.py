from dataclasses import dataclass
from typing import Final, Literal, final
lazy from collections.abc import Iterator, Mapping, Sequence

import msgspec
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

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
class LintLevel(msgspec.Struct, frozen=True):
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
class Lints(msgspec.Struct, frozen=True):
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
class LintTables(msgspec.Struct, frozen=True):
    rust: Mapping[str, str | LintLevel] = msgspec.field(
        default_factory=no_levels
    )
    clippy: Mapping[str, str | LintLevel] = msgspec.field(
        default_factory=no_levels
    )


@final
class WorkspaceTable(msgspec.Struct, frozen=True):
    dependencies: Dependencies = msgspec.field(default_factory=no_dependencies)
    lints: LintTables = msgspec.field(default_factory=LintTables)


@final
class WorkspaceManifest(msgspec.Struct, frozen=True):
    workspace: WorkspaceTable = msgspec.field(default_factory=WorkspaceTable)


@final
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
class PrioritisedLint(msgspec.Struct, frozen=True):
    level: Level
    priority: int | None = None


@final
class ExportedWorkspace(msgspec.Struct, frozen=True):
    resolver: str
    package: Package
    dependencies: Mapping[str, str | ExportedDependency]
    lints: Mapping[str, Mapping[str, Level | PrioritisedLint]]


@final
class ExportedRoot(msgspec.Struct, frozen=True):
    workspace: ExportedWorkspace


def exported_workspace(text: str) -> ExportedWorkspace:
    return msgspec.toml.decode(text, type=ExportedRoot, strict=True).workspace
