import re
from dataclasses import dataclass
from enum import Enum, auto
from itertools import islice
from pathlib import PurePosixPath
from re import compile
from typing import Final, final
lazy from collections.abc import Iterator, Mapping

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from tree_sitter import Node, Parser

from sm_tools.repository.core.rust import (
    COMMENTS,
    RUST,
    STRINGS,
    TEST_ATTRIBUTES,
    holds_tests,
)
lazy from sm_tools.repository.core.cargo_graph import Graph

ENGINE: FrozenOrderedSet[str] = FrozenOrderedSet(("data", "game", "app"))
ADDRESSED: FrozenOrderedSet[str] = FrozenOrderedSet(("game", "app"))
COLOUR_OWNERS: FrozenOrderedSet[str] = FrozenOrderedSet((
    "crates/clean/render/src/palette.rs",
    "crates/game/src/state/video.rs",
))
REPLAY: Final = "crates/verify/src/replay"
FAILURE_TEXT: Final = "failure_text"
README: Final = "crates/README.md"
TABLE_HEADER: Final = "| Crate | Owns | Workspace dependencies |"
TABLE_DIVIDER: Final = "| --- | --- | --- |"
LISTS: Final = FrozenOrderedSet(("arguments", "tuple_expression", "token_tree"))
TYPED: Final = FrozenOrderedSet((
    "parameter",
    "field_declaration",
    "let_declaration",
))
ITEMS: Final = FrozenOrderedSet(("function_item", "mod_item", "impl_item"))
ATTRIBUTES: Final = FrozenOrderedSet(("attribute_item", "inner_attribute_item"))
ADDRESS_TYPES: Final = FrozenOrderedSet(("BusAddress", "RomAddress"))
ADDRESS_FIELDS: Final = FrozenOrderedSet(("bank", "offset"))
BANK_DIGITS: Final = 2
OFFSET_DIGITS: Final = 4
H: Final = "[0-9A-Fa-f]"
END: Final = r"(?!\w)"
OBSERVER: Final = compile(rf"(?:[Pp]robes?|[Oo]bservers?){END}")
ADDRESS_FORMS: Final = "|".join((
    rf"0x7[EeFf]_?{H}{{4}}",
    rf"\${H}{{2}}:?{H}{{4}}",
    rf"0x[89A-Da-d]{H}_?[89A-Fa-f]{H}{{3}}",
    rf"0x21{H}{{2}}",
    rf"0x42{H}{{2}}",
    rf"0x43[0-7]{H}",
))
ADDRESS: Final = compile(f"(?:{ADDRESS_FORMS}){END}")
ROUTINE: Final = compile(rf"(?<!\w)(?:func|sub|loc)_{H}{{2}}_?{H}{{4}}{END}")
DEBUG: Final = compile(r"(?<!\{)(?:\{\{)*\{[^{}]*:[^{}]*\?\}")
COLOUR_DETAIL: Final = "use render::Colour for asset colours"
HEX: Final = compile(r"0x(?P<digits>[0-9A-Fa-f_]*)")


@final
@dataclass(frozen=True, slots=True, order=True)
class Finding:
    path: str
    line: int
    rule: str
    detail: str

    def text(self) -> str:
        place = f"{self.path}:{self.line}" if self.line else self.path
        return f"{self.rule}: {place}: {self.detail}"


def descendants(node: Node) -> Iterator[Node]:
    pending = [node]
    while pending:
        found = pending.pop()
        if found.type not in COMMENTS:
            yield found
            pending.extend(reversed(found.children))


def code(node: Node) -> FrozenList[Node]:
    return FrozenList(
        child for child in node.children if child.type not in COMMENTS
    )


def spelling(node: Node | None) -> str:
    return node.text.decode() if node is not None and node.text else ""


def last_segment(node: Node | None) -> str:
    _, _, name = spelling(node).rpartition("::")
    return name


def first_line(node: Node) -> str:
    return next(iter(spelling(node).splitlines()), "").strip()


def named(pattern: re.Pattern[str], node: Node) -> bool:
    return node.child_count == 0 and pattern.search(spelling(node)) is not None


def hex_width(node: Node) -> int | None:
    found = (
        HEX.match(spelling(node)) if node.type == "integer_literal" else None
    )
    return len(found.group("digits").replace("_", "")) if found else None


def split_pair(node: Node) -> bool:
    items = code(node)
    opening = next(iter(items), None)
    if node.type not in LISTS or (opening is not None and opening.type == "["):
        return False
    return any(
        hex_width(bank) == BANK_DIGITS
        and comma.type == ","
        and hex_width(offset) == OFFSET_DIGITS
        for bank, comma, offset in zip(
            items, islice(items, 1, None), islice(items, 2, None), strict=False
        )
    )


def unwrapped(node: Node | None) -> Node | None:
    while node is not None and node.type == "parenthesized_expression":
        node = next(iter(code(node)[1:-1]), None)
    return node


def address_fields(node: Node) -> bool:
    body = node.child_by_field_name("body")
    return (
        node.type == "struct_expression"
        and last_segment(node.child_by_field_name("name")) in ADDRESS_TYPES
        and any(
            spelling(field.child_by_field_name("field")) in ADDRESS_FIELDS
            and getattr(
                unwrapped(field.child_by_field_name("value")), "type", ""
            )
            == "integer_literal"
            for field in (body.named_children if body is not None else ())
        )
    )


def split_address(node: Node) -> bool:
    return split_pair(node) or address_fields(node)


def optional(node: Node | None) -> Node | None:
    if node is None or node.type != "generic_type":
        return node
    arguments = node.child_by_field_name("type_arguments")
    if last_segment(node.child_by_field_name("type")) != "Option":
        return None
    return next(iter(arguments.named_children), None) if arguments else None


def byte_slice(node: Node | None) -> bool:
    node = optional(node)
    inner = (
        node.child_by_field_name("type")
        if node is not None and node.type == "reference_type"
        else None
    )
    return (
        inner is not None
        and inner.type == "array_type"
        and spelling(inner.child_by_field_name("element")) == "u8"
    )


def raw_wram(node: Node) -> bool:
    name = node.child_by_field_name("pattern") or node.child_by_field_name(
        "name"
    )
    return (
        node.type in TYPED
        and any(part.lower() == "wram" for part in spelling(name).split("_"))
        and byte_slice(node.child_by_field_name("type"))
    )


def colour(node: Node) -> bool:
    name = spelling(node.child_by_field_name("name"))
    return node.type == "struct_item" and name.removeprefix("r#") == "Colour"


def expect(node: Node) -> bool:
    match node.named_children:
        case [Node(named_children=[first, *_]), *_]:
            return node.type in ATTRIBUTES and spelling(first) == "expect"
        case _:
            return False


def crate_of(path: str) -> str:
    match PurePosixPath(path).parts:
        case ("crates", "clean", crate, *_):
            return f"clean/{crate}"
        case ("crates", crate, *_):
            return crate
        case _:
            return ""


@final
class Kind(Enum):
    OBSERVER = auto()
    ROUTINE = auto()
    EXPECT = auto()
    ADDRESS = auto()
    SPLIT = auto()
    WRAM = auto()
    COLOUR = auto()


@final
@record
class Rule:
    name: str
    kind: Kind
    crates: FrozenOrderedSet[str] | None
    owners: FrozenOrderedSet[str]

    def covers(self, path: str) -> bool:
        return path not in self.owners and (
            self.crates is None or crate_of(path) in self.crates
        )


NONE: FrozenOrderedSet[str] = FrozenOrderedSet()
RULES: Final = FrozenList((
    Rule(
        name="rule 4 (no probe or observer)",
        kind=Kind.OBSERVER,
        crates=ENGINE,
        owners=NONE,
    ),
    Rule(
        name="K9 (no routine-label names)",
        kind=Kind.ROUTINE,
        crates=ENGINE,
        owners=NONE,
    ),
    Rule(name="K8 (no expect)", kind=Kind.EXPECT, crates=ENGINE, owners=NONE),
    Rule(
        name="rule 5 (no SNES address literal)",
        kind=Kind.ADDRESS,
        crates=ADDRESSED,
        owners=NONE,
    ),
    Rule(
        name="rule 5 (no split SNES address literal)",
        kind=Kind.SPLIT,
        crates=ADDRESSED,
        owners=NONE,
    ),
    Rule(
        name="rule 5 (no raw WRAM slice)",
        kind=Kind.WRAM,
        crates=ADDRESSED,
        owners=NONE,
    ),
    Rule(name="Colour", kind=Kind.COLOUR, crates=None, owners=COLOUR_OWNERS),
))


def detail(kind: Kind, node: Node) -> str | None:
    match kind:
        case Kind.OBSERVER:
            found = named(OBSERVER, node)
        case Kind.ROUTINE:
            found = named(ROUTINE, node)
        case Kind.ADDRESS:
            found = named(ADDRESS, node)
        case Kind.EXPECT:
            found = expect(node)
        case Kind.SPLIT:
            found = split_address(node)
        case Kind.WRAM:
            found = raw_wram(node)
        case Kind.COLOUR:
            return COLOUR_DETAIL if colour(node) else None
    return first_line(node) if found else None


def rust_findings(path: str, root: Node) -> Iterator[Finding]:
    rules = FrozenList(rule for rule in RULES if rule.covers(path))
    return (
        Finding(path, node.start_point.row + 1, rule.name, found)
        for node in descendants(root)
        for rule in rules
        if (found := detail(rule.kind, node)) is not None
    )


def test_attribute(node: Node) -> bool:
    return spelling(node).replace(" ", "") in TEST_ATTRIBUTES


def attributes(node: Node) -> Iterator[Node]:
    before = node.prev_named_sibling
    while before is not None and before.type in {"attribute_item", *COMMENTS}:
        yield before
        before = before.prev_named_sibling


def marked_test(node: Node) -> bool:
    return any(test_attribute(before) for before in attributes(node))


def test_modules(path: str, root: Node) -> FrozenList[str]:
    directory = path.removesuffix(".rs")
    return FrozenList(
        f"{directory}/{spelling(node.child_by_field_name('name'))}"
        for node in root.named_children
        if node.type == "mod_item"
        and node.child_by_field_name("body") is None
        and marked_test(node)
    )


def skipped(node: Node) -> bool:
    return (node.type in ITEMS and marked_test(node)) or (
        node.type == "function_item"
        and spelling(node.child_by_field_name("name")) == FAILURE_TEXT
    )


def debug_text(path: str, node: Node) -> Iterator[Finding]:
    if skipped(node):
        return
    if node.type in STRINGS and DEBUG.search(spelling(node)):
        detail = (
            f"{spelling(node)} formats with Debug; observe a value with"
            " `Observation::encoded` or an explicit name, and name an unforeseen"
            f" fault with `{FAILURE_TEXT}`"
        )
        yield Finding(
            path, node.start_point.row + 1, "replay Debug text", detail
        )
    for child in node.children:
        yield from debug_text(path, child)


def replay_findings(trees: Mapping[str, Node]) -> Iterator[Finding]:
    replay = FrozenOrderedDict(
        (path, root)
        for path, root in trees.items()
        if path == f"{REPLAY}.rs" or path.startswith(f"{REPLAY}/")
    )
    tested = FrozenList(
        module
        for path, root in replay.items()
        for module in test_modules(path, root)
    )
    for path, root in replay.items():
        module = path.removesuffix(".rs")
        if holds_tests(path) or any(
            module == test or module.startswith(f"{test}/") for test in tested
        ):
            continue
        yield from debug_text(path, root)


def source_findings(texts: Mapping[str, str]) -> FrozenList[Finding]:
    parser = Parser(RUST)
    trees = FrozenOrderedDict(
        (path, parser.parse(text.encode()).root_node)
        for path, text in texts.items()
    )
    return FrozenList(
        sorted((
            *(
                found
                for path, root in trees.items()
                for found in rust_findings(path, root)
            ),
            *replay_findings(trees),
        ))
    )


def table_name(cell: str) -> str:
    name = cell.strip().removeprefix("`").removesuffix("`")
    if not name or f"`{name}`" != cell.strip() or "`" in name or "|" in name:
        message = f"{README}: invalid crate name {cell}"
        raise ValueError(message)
    return name


def table_row(line: str) -> tuple[str, FrozenOrderedSet[str]]:
    match line.removeprefix("|").removesuffix("|").split("|"):
        case [name, _, dependencies]:
            listed = (
                FrozenList(table_name(cell) for cell in dependencies.split(","))
                if dependencies.strip() != "none"
                else FrozenList[str]()
            )
            if len(FrozenOrderedSet(listed)) != len(listed):
                message = f"{README}: {name.strip()} lists a dependency twice"
                raise ValueError(message)
            return table_name(name), FrozenOrderedSet(listed)
        case _:
            message = f"{README}: invalid crate row {line}"
            raise ValueError(message)


def documented(readme: str) -> FrozenOrderedDict[str, FrozenOrderedSet[str]]:
    lines = readme.splitlines()
    if TABLE_HEADER not in lines:
        message = f"{README}: missing crate table"
        raise ValueError(message)
    start = lines.index(TABLE_HEADER) + 1
    if lines[start : start + 1] != [TABLE_DIVIDER]:
        message = f"{README}: missing crate table"
        raise ValueError(message)
    rows: list[tuple[str, FrozenOrderedSet[str]]] = []
    for line in lines[start + 1 :]:
        if not line.startswith("|"):
            break
        rows.append(table_row(line))
    table = FrozenOrderedDict(rows)
    if len(table) != len(rows):
        message = f"{README}: duplicate crate row"
        raise ValueError(message)
    return table


def workspace(graph: Graph) -> FrozenOrderedDict[str, FrozenOrderedSet[str]]:
    members = FrozenOrderedDict(
        (node.id, node.name)
        for node in graph.nodes.values()
        if node.id in graph.members
    )
    return FrozenOrderedDict(
        (
            node.name,
            FrozenOrderedSet(
                name
                for target in node.edges
                if (name := members.get(target)) is not None
            ),
        )
        for node in graph.nodes.values()
        if node.id in members
    )


def inventory_findings(graph: Graph, readme: str) -> FrozenList[Finding]:
    expected = workspace(graph)
    table = documented(readme)
    path, rule = README, "crate inventory"
    return FrozenList((
        *(
            Finding(path, 0, rule, f"missing row for {name}")
            for name in expected
            if name not in table
        ),
        *(
            Finding(path, 0, rule, f"{name} is missing {dependency}")
            for name, used in expected.items()
            for dependency in used - table.get(name, used)
        ),
        *(
            Finding(path, 0, rule, f"{name} has stale dependency {dependency}")
            for name, used in expected.items()
            for dependency in table.get(name, used) - used
        ),
        *(
            Finding(path, 0, rule, f"stale row for {name}")
            for name in table
            if name not in expected
        ),
    ))
