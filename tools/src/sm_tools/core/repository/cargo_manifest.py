from pathlib import PurePosixPath
from typing import final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedDict
from std.record import amend, field, record, to
lazy from checks.base.schema import FrozenTomlValue
lazy from std.collections import OrderedSequence


@final
@record
class DependencyTable:
    version: str | None = None
    features: FrozenList[str] | None = None
    package: str | None = None
    path: PurePosixPath | None = None
    git: FrozenTomlValue | None = None
    registry: FrozenTomlValue | None = None
    registry_index: FrozenTomlValue | None = None
    workspace: bool | None = None


@final
@record
class Dependency:
    table: DependencyTable
    extra: FrozenList[str]


type Dependencies = FrozenOrderedDict[str, Dependency]


def no_dependencies() -> Dependencies:
    return FrozenOrderedDict[str, Dependency]()


def no_levels() -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict[str, str]()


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


@final
@record
class Lints:
    workspace: bool | None


def no_targets() -> FrozenOrderedDict[str, Scope]:
    return FrozenOrderedDict[str, Scope]()


@final
@record
class Manifest:
    scope: Scope = field(default_factory=Scope)
    lints: Lints | None = None
    target: FrozenOrderedDict[str, Scope] = field(default_factory=no_targets)

    def inherits_lints(self) -> bool:
        return self.lints is not None and self.lints.workspace is True

    def scopes(self) -> Iterator[tuple[Dependencies, str]]:
        yield from self.scope.kinds()
        for scope in self.target.values():
            yield from scope.kinds()


@final
@record
class LintTables:
    rust: FrozenOrderedDict[str, str] = field(default_factory=no_levels)
    clippy: FrozenOrderedDict[str, str] = field(default_factory=no_levels)


def no_lints() -> LintTables:
    return LintTables()


@final
@record
class WorkspaceTable:
    dependencies: Dependencies = field(default_factory=no_dependencies)
    lints: LintTables = field(default_factory=no_lints)


def with_features(
    found: Dependency,
    *,
    features: OrderedSequence[str],
) -> Dependency:
    return Dependency(
        table=amend(
            found.table, to(DependencyTable, features=FrozenList.of(features))
        ),
        extra=found.extra,
    )
