import re
from itertools import accumulate, islice, takewhile
from typing import Final, final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
lazy from std.collections import (
    OrderedSequence,
    OrderedSet,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.repository.core.markdown import parse

LIST: Final = "docs/behaviours/cleanroom/MECHANISMS.md"
SPECS: Final = "docs/behaviours/"
LABEL: Final = "Mechanisms:"
CRATES: Final = FrozenList(("types", "render", "actors", "collision"))
AREA_CRATES: Final = FrozenList(("actors", "collision"))
SHARED: Final = "## Shared mechanisms"
DOMAIN: Final = "## Domain modules"
AREA: Final = "## Area crate modules"
HEADER: Final = "## Header"
NAME: Final = re.compile(r"[A-Za-z0-9_]*")
CONTINUATION: Final = re.compile(r",[ \t]*\n[ \t]+")


@final
@record
class Listed:
    shared: FrozenList[str]
    domain: FrozenList[str]
    area: FrozenList[str]


@final
@record
class Sectioned:
    heading: str | None
    line: str


def row_module(line: str, *, crates: ReadableSequence[str]) -> str | None:
    if not line.startswith("|"):
        return None
    first, _, _ = line.removeprefix("|").partition("|")
    for crate in crates:
        _, found, after = first.partition(f"`{crate}::")
        name = NAME.match(after)
        if found and name is not None and name.group():
            return f"{crate}::{name.group()}"
    return None


def _sectioned(previous: Sectioned, line: str) -> Sectioned:
    if line.startswith("## "):
        return Sectioned(heading=line.rstrip(), line=line)
    return Sectioned(heading=previous.heading, line=line)


def sectioned(text: str) -> Iterator[Sectioned]:
    placed = accumulate(
        text.splitlines(),
        _sectioned,
        initial=Sectioned(heading=None, line=""),
    )
    return (
        line
        for line in islice(placed, 1, None)
        if not line.line.startswith("## ")
    )


def rows(text: str, *, heading: str) -> Iterator[str]:
    crates = AREA_CRATES if heading == AREA else CRATES
    return (
        name
        for placed in sectioned(text)
        if placed.heading == heading
        and (name := row_module(placed.line, crates=crates)) is not None
    )


def listed(text: str) -> Listed:
    return Listed(
        shared=FrozenList(rows(text, heading=SHARED)),
        domain=FrozenList(rows(text, heading=DOMAIN)),
        area=FrozenList(rows(text, heading=AREA)),
    )


def is_spec(path: str) -> bool:
    stem = path.removeprefix(SPECS).removesuffix(".md")
    return (
        path.startswith(SPECS)
        and path.endswith(".md")
        and bool(stem)
        and "." not in stem
        and "/" not in stem
    )


def _in_header(line: str) -> bool:
    return not line.startswith("##") or line.rstrip() == HEADER


def declarations(spec: str) -> OrderedSequence[str]:
    markdown = parse(spec)
    prose = (
        "" if number in markdown.non_prose else line
        for number, line in enumerate(markdown.lines, start=1)
    )
    header = "\n".join(takewhile(_in_header, prose))
    return FrozenList(
        line.removeprefix(LABEL).strip()
        for line in CONTINUATION.sub(", ", header).splitlines()
        if line.startswith(LABEL)
    )


def quoted(token: str) -> str:
    escaped = token.replace("\\", "\\\\").replace('"', '\\"')
    return f'"{escaped}"'


def unquoted(token: str) -> str:
    ticked = len(token) > 1 and token.startswith("`") and token.endswith("`")
    return token.removeprefix("`").removesuffix("`") if ticked else token


def spec_findings(
    path: str, *, spec: str, shared: OrderedSet[str]
) -> Iterator[str]:
    values = declarations(spec)
    if not values:
        return iter((
            f"mechanisms: {path}: add a `{LABEL}` line to the header with the shared mechanisms from {LIST}, or write `{LABEL} none`",
        ))
    value, *more = values
    if more:
        return iter((
            f"mechanisms: {path}: use one `{LABEL}` line with the shared mechanisms from {LIST}",
        ))
    tokens = () if value == "none" else value.split(",")
    return (
        f"mechanisms: {path}: `{LABEL}` item {quoted(token)} must name a shared mechanism from {LIST}"
        for token in (item.strip() for item in tokens)
        if unquoted(token) not in shared
    )


def findings(
    declared: OrderedSet[str],
    *,
    text: str,
    at_base: str | None,
    specs: ReadableMapping[str, str],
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
            for finding in spec_findings(path, spec=spec, shared=shared)
        ),
    ))
