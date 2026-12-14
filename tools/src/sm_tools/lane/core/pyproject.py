from typing import final

from std.record import record


@final
@record
class DependencyPin:
    rev: str


@final
@record
class UvSources:
    checks: DependencyPin


@final
@record
class UvConfig:
    sources: UvSources


@final
@record
class ToolConfig:
    uv: UvConfig


@final
@record
class Pyproject:
    tool: ToolConfig
