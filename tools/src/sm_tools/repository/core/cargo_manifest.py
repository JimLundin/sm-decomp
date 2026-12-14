from dataclasses import dataclass, field, replace
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict


@dataclass(frozen=True, slots=True)
class LintLevel:
    level: str


@dataclass(frozen=True, slots=True)
class DependencyTable:
    version: str | None = None
    features: Sequence[str] | None = None
    package: str | None = None
    path: str | None = None
    git: object = None
    registry: object = None
    registry_index: object = None
    workspace: bool | None = None


@dataclass(frozen=True, slots=True)
class Dependency:
    table: DependencyTable
    extra: FrozenList[str]


type Dependencies = Mapping[str, Dependency]


def no_dependencies() -> Dependencies:
    return FrozenOrderedDict[str, Dependency]()


def no_levels() -> Mapping[str, str | LintLevel]:
    return FrozenOrderedDict[str, str | LintLevel]()


@dataclass(frozen=True, slots=True, kw_only=True)
class Scope:
    dependencies: Dependencies = field(default_factory=no_dependencies)
    dev_dependencies: Dependencies = field(default_factory=no_dependencies)
    dev_dependencies_underscore: Dependencies = field(
        default_factory=no_dependencies
    )

    def kinds(self) -> Iterator[tuple[Dependencies, str]]:
        yield self.dependencies, "normal"
        yield self.dev_dependencies, "dev"
        yield self.dev_dependencies_underscore, "dev"


@dataclass(frozen=True, slots=True)
class Lints:
    workspace: bool | None = None


def no_targets() -> Mapping[str, Scope]:
    return FrozenOrderedDict[str, Scope]()


@dataclass(frozen=True, slots=True, kw_only=True)
class Manifest(Scope):
    lints: Lints | None = None
    target: Mapping[str, Scope] = field(default_factory=no_targets)

    def scopes(self) -> Iterator[tuple[Dependencies, str]]:
        yield from self.kinds()
        for scope in self.target.values():
            yield from scope.kinds()


@dataclass(frozen=True, slots=True)
class LintTables:
    rust: Mapping[str, str | LintLevel] = field(default_factory=no_levels)
    clippy: Mapping[str, str | LintLevel] = field(default_factory=no_levels)


def no_lints() -> LintTables:
    return LintTables()


@dataclass(frozen=True, slots=True, kw_only=True)
class WorkspaceTable:
    dependencies: Dependencies = field(default_factory=no_dependencies)
    lints: LintTables = field(default_factory=no_lints)


def with_features(found: Dependency, features: Sequence[str]) -> Dependency:
    return Dependency(replace(found.table, features=features), found.extra)


def lint_level(value: str | LintLevel) -> str:
    return value if isinstance(value, str) else value.level
