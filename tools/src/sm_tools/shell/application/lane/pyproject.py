from pathlib import Path
from typing import TypedDict

from std.codec import TomlValue

from sm_tools.core.repository.data import RepositoryDataError
from sm_tools.shell.application.repository_data import read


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


def standards_revision(path: Path) -> str:
    match read(path, schema=Pyproject):
        case {"tool": {"uv": {"sources": {"checks": {"rev": revision}}}}}:
            return revision
        case _:
            message = f"{path}: no standards revision"
            raise RepositoryDataError(message=message)
