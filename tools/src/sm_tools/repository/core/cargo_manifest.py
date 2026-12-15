from dataclasses import field, replace
from typing import TypedDict, final
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.schema import TomlValue


class LintLevel(TypedDict, extra_items=TomlValue):
    level: str


@final
@record
class DependencyTable:
    version: str | None = None
    features: Sequence[str] | None = None
    package: str | None = None
    path: str | None = None
    git: object = None
    registry: object = None
    registry_index: object = None
    workspace: bool | None = None


@final
@record
class Dependency:
    table: DependencyTable
    extra: FrozenList[str]


type Dependencies = Mapping[str, Dependency]


def no_dependencies() -> Dependencies:
    return FrozenOrderedDict[str, Dependency]()


def no_levels() -> Mapping[str, str | LintLevel]:
    return FrozenOrderedDict[str, str | LintLevel]()


@final
@record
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


class Lints(TypedDict, total=False, extra_items=TomlValue):
    workspace: bool | None


def no_targets() -> Mapping[str, Scope]:
    return FrozenOrderedDict[str, Scope]()


@final
@record
class Manifest:
    scope: Scope = field(default_factory=Scope)
    lints: Lints | None = None
    target: Mapping[str, Scope] = field(default_factory=no_targets)

    def scopes(self) -> Iterator[tuple[Dependencies, str]]:
        yield from self.scope.kinds()
        for scope in self.target.values():
            yield from scope.kinds()


@final
@record
class LintTables:
    rust: Mapping[str, str | LintLevel] = field(default_factory=no_levels)
    clippy: Mapping[str, str | LintLevel] = field(default_factory=no_levels)


def no_lints() -> LintTables:
    return LintTables()


@final
@record
class WorkspaceTable:
    dependencies: Dependencies = field(default_factory=no_dependencies)
    lints: LintTables = field(default_factory=no_lints)


def with_features(found: Dependency, *, features: Sequence[str]) -> Dependency:
    return Dependency(
        table=replace(found.table, features=features), extra=found.extra
    )


def lint_level(value: str | LintLevel) -> str:
    return value if isinstance(value, str) else value.get("level")
