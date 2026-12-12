import re
from dataclasses import dataclass
from typing import Final, final
lazy from collections.abc import Iterator, Mapping

from std.collections import FrozenList, FrozenOrderedSet

LIST: Final = "docs/cleanroom/MECHANISMS.md"
SPECS: Final = "docs/behaviours/"
LABEL: Final = "Mechanisms:"
CRATES: Final = FrozenList(("types", "render", "actors", "collision"))
AREA_CRATES: Final = FrozenList(("actors", "collision"))
SHARED: Final = "## Shared mechanisms"
DOMAIN: Final = "## Domain modules"
AREA: Final = "## Area crate modules"
HEADER: Final = "## Header"
NAME: Final = re.compile(r"[A-Za-z0-9_]*")
FENCES: Final = FrozenList(("`", "~"))
SHORTEST_FENCE: Final = 3


@final
@dataclass(frozen=True, slots=True)
class Listed:
    shared: FrozenList[str]
    domain: FrozenList[str]
    area: FrozenList[str]


@final
@dataclass(frozen=True, slots=True)
class Fence:
    mark: str
    width: int


def row_module(line: str, crates: FrozenList[str]) -> str | None:
    if not line.startswith("|"):
        return None
    first, _, _ = line.removeprefix("|").partition("|")
    for crate in crates:
        _, found, after = first.partition(f"`{crate}::")
        name = NAME.match(after)
        if found and name is not None and name.group():
            return f"{crate}::{name.group()}"
    return None


def sectioned(text: str) -> Iterator[tuple[str | None, str]]:
    heading: str | None = None
    for line in text.splitlines():
        if line.startswith("## "):
            heading = line.rstrip()
        else:
            yield heading, line


def rows(text: str, heading: str) -> FrozenList[str]:
    crates = AREA_CRATES if heading == AREA else CRATES
    return FrozenList(
        name
        for section, line in sectioned(text)
        if section == heading and (name := row_module(line, crates)) is not None
    )


def listed(text: str) -> Listed:
    return Listed(rows(text, SHARED), rows(text, DOMAIN), rows(text, AREA))


def is_spec(path: str) -> bool:
    stem = path.removeprefix(SPECS).removesuffix(".md")
    return (
        path.startswith(SPECS)
        and path.endswith(".md")
        and bool(stem)
        and "." not in stem
        and "/" not in stem
    )


def fence_marker(line: str) -> Fence | None:
    for mark in FENCES:
        width = len(line) - len(line.lstrip(mark))
        if width >= SHORTEST_FENCE:
            return Fence(mark, width)
    return None


def closes(fence: Fence, marker: Fence | None, trimmed: str) -> bool:
    return (
        marker is not None
        and marker.mark == fence.mark
        and marker.width >= fence.width
        and marker.width == len(trimmed)
    )


def outside_fences(spec: str) -> Iterator[str]:
    fence: Fence | None = None
    for line in spec.splitlines():
        trimmed = line.strip()
        marker = fence_marker(trimmed)
        if fence is None and marker is None:
            yield line
        elif fence is None:
            fence = marker
        elif closes(fence, marker, trimmed):
            fence = None


def declarations(spec: str) -> FrozenList[str]:
    found: list[str] = []
    for line in outside_fences(spec):
        if line.startswith("##") and line.rstrip() != HEADER:
            break
        if line.startswith(LABEL):
            found.append(line.removeprefix(LABEL).strip())
    return FrozenList(found)


def quoted(token: str) -> str:
    escaped = token.replace("\\", "\\\\").replace('"', '\\"')
    return f'"{escaped}"'


def unquoted(token: str) -> str:
    ticked = len(token) > 1 and token.startswith("`") and token.endswith("`")
    return token.removeprefix("`").removesuffix("`") if ticked else token


def spec_findings(
    path: str, spec: str, shared: FrozenOrderedSet[str]
) -> FrozenList[str]:
    values = declarations(spec)
    if not values:
        return FrozenList((
            f"mechanisms: {path}: add a `{LABEL}` line to the header with the shared mechanisms from {LIST}, or write `{LABEL} none`",
        ))
    value, *more = values
    if more:
        return FrozenList((
            f"mechanisms: {path}: use one `{LABEL}` line with the shared mechanisms from {LIST}",
        ))
    tokens = () if value == "none" else value.split(",")
    return FrozenList(
        f"mechanisms: {path}: `{LABEL}` item {quoted(token)} must name a shared mechanism from {LIST}"
        for token in (item.strip() for item in tokens)
        if unquoted(token) not in shared
    )


def findings(
    declared: FrozenOrderedSet[str],
    text: str,
    at_base: str | None,
    specs: Mapping[str, str],
) -> FrozenList[str]:
    rows = listed(text)
    modules = FrozenOrderedSet(sorted(declared))
    named = FrozenOrderedSet(
        sorted(FrozenOrderedSet((*rows.shared, *rows.domain, *rows.area)))
    )
    before = (
        FrozenOrderedSet(listed(at_base).domain)
        if at_base is not None
        else None
    )
    shared = FrozenOrderedSet(rows.shared)
    return FrozenList((
        *(
            f"mechanisms: {LIST} lists `{name}`, which its crate's lib.rs doesn't declare: remove its row"
            for name in named
            if name not in modules
        ),
        *(
            f'mechanisms: `{name}` is a module {LIST} doesn\'t list: build with the mechanism the list names for its shape, or add a row under "Shared mechanisms" with the rows it holds and the specs that state them; a family\'s or a domain\'s own module of an area crate takes a row under "Area crate modules"'
            for name in modules
            if name not in named
        ),
        *(
            f"mechanisms: {LIST} adds `{name}` to the domain modules, which only shrink: a new module of types is a shared mechanism, or the State belongs in its domain's own crate"
            for name in rows.domain
            if before is not None and name not in before
        ),
        *(
            finding
            for path, spec in specs.items()
            for finding in spec_findings(path, spec, shared)
        ),
    ))
