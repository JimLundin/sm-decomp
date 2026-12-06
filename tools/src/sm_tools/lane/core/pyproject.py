from dataclasses import dataclass


@dataclass(frozen=True, slots=True)
class DependencyPin:
    rev: str


@dataclass(frozen=True, slots=True)
class UvSources:
    ordered: DependencyPin


@dataclass(frozen=True, slots=True)
class UvConfig:
    sources: UvSources


@dataclass(frozen=True, slots=True)
class ToolConfig:
    uv: UvConfig


@dataclass(frozen=True, slots=True)
class Pyproject:
    tool: ToolConfig
