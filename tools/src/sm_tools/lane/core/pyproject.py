from typing import TypedDict

from std.schema import TomlValue


class DependencyPin(TypedDict, extra_items=TomlValue):
    rev: str


class UvSources(TypedDict, extra_items=TomlValue):
    checks: DependencyPin


class UvConfig(TypedDict, extra_items=TomlValue):
    sources: UvSources


class ToolConfig(TypedDict, extra_items=TomlValue):
    uv: UvConfig


class Pyproject(TypedDict, extra_items=TomlValue):
    tool: ToolConfig
