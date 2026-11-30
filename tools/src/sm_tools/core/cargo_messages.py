import json
from dataclasses import dataclass
from typing import cast
lazy from collections.abc import Mapping

from ordered import FrozenList, FrozenOrderedDict

from sm_tools.core.decoded import array, is_table, table, text


@dataclass(frozen=True, slots=True)
class Artifact:
    name: str | None
    manifest_path: str | None
    kind: FrozenList[str]
    test: bool
    executable: str


@dataclass(frozen=True, slots=True)
class BuildError:
    message: str
    file: str | None = None
    start: int | None = None
    line: int | None = None


def diagnostic(value: object) -> BuildError | None:
    if not is_table(value) or value.get("level") != "error":
        return None
    span = next(
        (
            item
            for item in array(value.get("spans", []))
            if is_table(item) and item.get("is_primary") is True
        ),
        FrozenOrderedDict[str, object](),
    )
    file = span.get("file_name")
    start = span.get("byte_start")
    line = span.get("line_start")
    return BuildError(
        str(value.get("message")),
        file if isinstance(file, str) else None,
        start if isinstance(start, int) else None,
        line if isinstance(line, int) else None,
    )


def artifact(row: Mapping[str, object]) -> Artifact | None:
    executable = row.get("executable")
    if row.get("reason") != "compiler-artifact" or not isinstance(
        executable, str
    ):
        return None
    target = table(row.get("target", {}))
    profile = table(row.get("profile", {}))
    name = target.get("name")
    manifest = row.get("manifest_path")
    return Artifact(
        name if isinstance(name, str) else None,
        manifest if isinstance(manifest, str) else None,
        FrozenList(text(item) for item in array(target.get("kind", []))),
        profile.get("test") is True,
        executable,
    )


def messages(output: str) -> FrozenList[Artifact | BuildError]:
    decoded: list[Artifact | BuildError] = []
    for line in output.splitlines():
        row = cast("object", json.loads(line))
        if is_table(row) and (
            result := artifact(row) or diagnostic(row.get("message"))
        ):
            decoded.append(result)
    return FrozenList(decoded)
