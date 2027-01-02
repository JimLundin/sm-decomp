import re
from enum import Enum, auto
from itertools import accumulate, islice
from pathlib import PurePosixPath
from typing import Final, final
lazy from collections.abc import Iterator
lazy from re import Pattern

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from tree_sitter import Node, Parser
lazy from std.collections import OrderedMapping, OrderedSequence, OrderedSet

from sm_tools.core.ci import named_cases
from sm_tools.core.ci.video_write import writes
from sm_tools.core.faults.check_mutants import (
    CATALOGUE_ENTRY,
    MANIFEST,
    Fenced,
    after_fences,
    outside_fences,
)
from sm_tools.core.repository.cargo_graph import closure
from sm_tools.core.repository.rust import (
    COMMENTS,
    RUST,
    STRINGS,
    TEST_ATTRIBUTES,
    holds_tests,
)
lazy from sm_tools.core.repository.cargo_graph import Graph, Resolved

ENGINE: Final[FrozenOrderedSet[str]] = FrozenOrderedSet("data", "game", "app")
ADDRESSED: Final[FrozenOrderedSet[str]] = FrozenOrderedSet("game", "app")
COLOUR_OWNERS: Final = FrozenOrderedSet[str](
    "crates/clean/render/src/palette.rs",
    "crates/game/src/state/video.rs",
)
VRAM_MAP: Final = "crates/game/src/exact/vram_map.rs"
ASSETS: Final = "crates/data/src/assets/"
REPLAY: Final = "crates/verify/src/replay"
FAILURE_TEXT: Final = "failure_text"
LEDGER: Final = "tools/ledgers/crate-dependencies.toml"
REGISTRY_LEDGER: Final = "tools/ledgers/engine-registry-dependencies.toml"
PROTECTED_CRATES: Final = FrozenOrderedSet(
    "canonical",
    "data",
    "game",
    "verify",
)
DEPENDENCY_KINDS: Final = FrozenOrderedSet[str]("normal", "build", "dev")
BUILD_KINDS: Final = FrozenOrderedSet[str]("normal", "build")
CRATES_IO: Final = "registry+https://github.com/rust-lang/crates.io-index"
APP_ROOT: Final = PurePosixPath("crates/app")
LISTS: Final = FrozenOrderedSet("arguments", "tuple_expression", "token_tree")
TYPED: Final = FrozenOrderedSet(
    "parameter",
    "field_declaration",
    "let_declaration",
)
ITEMS: Final = FrozenOrderedSet("function_item", "mod_item", "impl_item")
ATTRIBUTES: Final = FrozenOrderedSet("attribute_item", "inner_attribute_item")
ADDRESS_TYPES: Final = FrozenOrderedSet("BusAddress", "RomAddress")
RAW_ELEMENTS: Final = FrozenOrderedSet("u8", "u16")
ADDRESS_FIELDS: Final = FrozenOrderedSet("bank", "offset")
BANK_DIGITS: Final = 2
OFFSET_DIGITS: Final = 4
H: Final = "[0-9A-Fa-f]"
END: Final = r"(?!\w)"
OBSERVER: Final = re.compile(rf"(?:[Pp]robes?|[Oo]bservers?){END}")
IDENTIFIERS: Final = FrozenOrderedSet(
    "identifier",
    "type_identifier",
    "field_identifier",
    "shorthand_field_identifier",
)
CAMEL: Final = re.compile(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])")
HER: Final = "her"
HER_DETAIL: Final = (
    "this name says her for Samus; fix: name it samus_… or player_…"
    " (SamusPoses, player_height)"
)
HER_RULE: Final = "Samus naming (no her)"
HER_NAME_DETAIL: Final = (
    "this name says her for Samus; fix: name it for Samus"
    " (SamusBlink, samus-last-pose)"
)
WORDS: Final = re.compile(r"[_\-/]")
FAULT_NAME: Final = re.compile(r'(?:name|rule) = "(?P<name>[^"]*)"')
ADDRESS_FORMS: Final = "|".join((
    rf"0x7[EeFf]_?{H}{{4}}",
    rf"\${H}{{2}}:?{H}{{4}}",
    rf"0x[89A-Da-d]{H}_?[89A-Fa-f]{H}{{3}}",
    rf"0x21{H}{{2}}",
    rf"0x42{H}{{2}}",
    rf"0x43[0-7]{H}",
))
ADDRESS: Final = re.compile(f"(?:{ADDRESS_FORMS}){END}")
ROUTINE: Final = re.compile(rf"(?<!\w)(?:func|sub|loc)_{H}{{2}}_?{H}{{4}}{END}")
DEBUG: Final = re.compile(r"(?<!\{)(?:\{\{)*\{[^{}]*:[^{}]*\?\}")
COLOUR_DETAIL: Final = "use render::Colour for asset colours"
LEGACY_NAMES: Final = FrozenOrderedSet("rename", "alias")
LEGACY_DETAIL: Final = (
    "this keeps a legacy data name;"
    " fix: rename the data to the Rust name, or drop the field"
)
HEX: Final = re.compile(r"0x(?P<digits>[0-9A-Fa-f_]*)")


@final
@record
class Finding:
    path: PurePosixPath
    line: int
    rule: str
    detail: str

    def text(self) -> str:
        place = f"{self.path}:{self.line}" if self.line else str(self.path)
        return f"{self.rule}: {place}: {self.detail}"


def descendants(node: Node) -> Iterator[Node]:
    if node.type in COMMENTS:
        return
    yield node
    for child in node.children:
        yield from descendants(child)


def code(node: Node) -> OrderedSequence[Node]:
    return FrozenList.of(
        child for child in node.children if child.type not in COMMENTS
    )


def spelling(node: Node | None) -> str:
    return node.text.decode() if node is not None and node.text else ""


def last_segment(node: Node | None) -> str:
    _, _, name = spelling(node).rpartition("::")
    return name


def first_line(node: Node) -> str:
    lines = spelling(node).splitlines()
    return next(iter(lines), "").strip()


def named(pattern: Pattern[str], *, node: Node) -> bool:
    return node.child_count == 0 and pattern.search(spelling(node)) is not None


def names_her(name: str) -> bool:
    return HER in WORDS.split(CAMEL.sub("_", name).lower())


def says_her(node: Node) -> bool:
    return node.type in IDENTIFIERS and names_her(
        spelling(node).removeprefix("r#")
    )


def hex_width(node: Node) -> int | None:
    found = (
        HEX.match(spelling(node)) if node.type == "integer_literal" else None
    )
    return len(found.group("digits").replace("_", "")) if found else None


def bank_and_offset(window: OrderedSequence[Node]) -> bool:
    match window:
        case [bank, comma, offset]:
            return (
                hex_width(bank) == BANK_DIGITS
                and comma.type == ","
                and hex_width(offset) == OFFSET_DIGITS
            )
        case _:
            return False


def split_pair(node: Node) -> bool:
    items = code(node)
    opening = next(iter(items), None)
    if node.type not in LISTS or (opening is not None and opening.type == "["):
        return False
    return any(
        bank_and_offset(FrozenList.of(items[at : at + 3]))
        for at in range(len(items))
    )


def unwrapped(node: Node | None) -> Node | None:
    if node is None or node.type != "parenthesized_expression":
        return node
    children = code(node)
    inside = next(iter(children[1:-1]), None)
    return unwrapped(inside)


def address_fields(node: Node) -> bool:
    body = node.child_by_field_name("body")
    return (
        node.type == "struct_expression"
        and last_segment(node.child_by_field_name("name")) in ADDRESS_TYPES
        and any(
            spelling(field.child_by_field_name("field")) in ADDRESS_FIELDS
            and (value := unwrapped(field.child_by_field_name("value")))
            is not None
            and value.type == "integer_literal"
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
    held = optional(node)
    inner = (
        held.child_by_field_name("type")
        if held is not None and held.type == "reference_type"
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


def legacy_name(node: Node) -> bool:
    match node.named_children:
        case [Node(type="attribute", named_children=[path, arguments, *_]), *_]:
            return (
                node.type in ATTRIBUTES
                and spelling(path) == "serde"
                and any(
                    child.type == "identifier"
                    and spelling(child) in LEGACY_NAMES
                    for child in arguments.children
                )
            )
        case _:
            return False


def crate_of(git_name: str) -> str:
    match PurePosixPath(git_name).parts:
        case ("crates", "clean", crate, *_):
            return f"clean/{crate}"
        case ("crates", crate, *_):
            return crate
        case _:
            return ""


class Kind(Enum):
    OBSERVER = auto()
    HER = auto()
    ROUTINE = auto()
    EXPECT = auto()
    ADDRESS = auto()
    SPLIT = auto()
    WRAM = auto()
    COLOUR = auto()
    NAMED_CASE = auto()
    LEGACY_NAME = auto()


class CrateScope(Enum):
    ALL = auto()


@final
@record
class Rule:
    name: str
    kind: Kind
    crates: FrozenOrderedSet[str] | CrateScope
    owners: FrozenOrderedSet[str]

    def covers(self, git_name: str) -> bool:
        return git_name not in self.owners and (
            self.crates is CrateScope.ALL or crate_of(git_name) in self.crates
        )


NONE: Final = FrozenOrderedSet[str]()
RULES: Final = FrozenList(
    Rule(
        name="rule 4 (no probe or observer)",
        kind=Kind.OBSERVER,
        crates=ENGINE,
        owners=NONE,
    ),
    Rule(
        name=HER_RULE,
        kind=Kind.HER,
        crates=CrateScope.ALL,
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
    Rule(
        name="Colour",
        kind=Kind.COLOUR,
        crates=CrateScope.ALL,
        owners=COLOUR_OWNERS,
    ),
    Rule(
        name=named_cases.RULE,
        kind=Kind.NAMED_CASE,
        crates=CrateScope.ALL,
        owners=NONE,
    ),
    Rule(
        name="legacy name (no serde rename or alias)",
        kind=Kind.LEGACY_NAME,
        crates=CrateScope.ALL,
        owners=NONE,
    ),
)


def detail(kind: Kind, *, node: Node) -> str | None:
    match kind:
        case Kind.HER:
            return f"{spelling(node)}: {HER_DETAIL}" if says_her(node) else None
        case Kind.COLOUR:
            return COLOUR_DETAIL if colour(node) else None
        case Kind.NAMED_CASE:
            return named_cases.rust_finding(node)
        case Kind.LEGACY_NAME:
            return LEGACY_DETAIL if legacy_name(node) else None
        case _:
            return first_line(node) if matched(kind, node=node) else None


def matched(kind: Kind, *, node: Node) -> bool:
    match kind:
        case Kind.EXPECT:
            return expect(node)
        case Kind.SPLIT:
            return split_address(node)
        case Kind.WRAM:
            return raw_wram(node)
        case _:
            pattern = name_pattern(kind)
            return pattern is not None and named(pattern, node=node)


def name_pattern(kind: Kind) -> Pattern[str] | None:
    match kind:
        case Kind.OBSERVER:
            return OBSERVER
        case Kind.ROUTINE:
            return ROUTINE
        case Kind.ADDRESS:
            return ADDRESS
        case _:
            return None


def rust_findings(git_name: str, *, root: Node) -> Iterator[Finding]:
    rules = FrozenList.of(rule for rule in RULES if rule.covers(git_name))
    return (
        Finding(
            path=PurePosixPath(git_name),
            line=node.start_point.row + 1,
            rule=rule.name,
            detail=found,
        )
        for node in descendants(root)
        for rule in rules
        if (found := detail(rule.kind, node=node)) is not None
    )


def test_attribute(node: Node) -> bool:
    return spelling(node).replace(" ", "") in TEST_ATTRIBUTES


def attributes(node: Node) -> Iterator[Node]:
    before = node.prev_named_sibling
    if before is None or before.type not in {"attribute_item", *COMMENTS}:
        return
    yield before
    yield from attributes(before)


def marked_test(node: Node) -> bool:
    return any(test_attribute(before) for before in attributes(node))


def out_of_line_test_module(node: Node) -> bool:
    return (
        node.type == "mod_item"
        and node.child_by_field_name("body") is None
        and marked_test(node)
    )


def test_modules(source_name: str, *, root: Node) -> Iterator[str]:
    directory = source_name.removesuffix(".rs")
    return (
        f"{directory}/{spelling(node.child_by_field_name('name'))}"
        for node in root.named_children
        if out_of_line_test_module(node)
    )


def skipped(node: Node) -> bool:
    return (node.type in ITEMS and marked_test(node)) or (
        node.type == "function_item"
        and spelling(node.child_by_field_name("name")) == FAILURE_TEXT
    )


def literal_vram_base(expression: Node | None) -> bool:
    node = unwrapped(expression)
    if node is None:
        return False
    if node.type == "binary_expression":
        return literal_vram_base(node.child_by_field_name("left"))
    return node.type == "integer_literal"


def raw_vram_place(node: Node) -> bool:
    if node.type == "range_expression":
        return any(
            hex_width(child) == OFFSET_DIGITS for child in node.named_children
        )
    if (
        node.type != "call_expression"
        or last_segment(node.child_by_field_name("function")) != "VramWord"
    ):
        return False
    args = node.child_by_field_name("arguments")
    return args is not None and any(
        literal_vram_base(arg) for arg in args.named_children
    )


def vram_places(git_name: str, *, node: Node) -> Iterator[Finding]:
    if node.type in COMMENTS or (node.type in ITEMS and marked_test(node)):
        return
    if raw_vram_place(node):
        yield Finding(
            path=PurePosixPath(git_name),
            line=node.start_point.row + 1,
            rule="VRAM placement",
            detail="use game::exact::vram_map for literal word addresses and ranges",
        )
    for child in node.named_children:
        yield from vram_places(git_name, node=child)


def vram_findings(trees: OrderedMapping[str, Node]) -> Iterator[Finding]:
    game = "crates/game/src/"
    tested = FrozenList.of(
        module
        for path, root in trees.items()
        if path.startswith(game)
        for module in test_modules(path, root=root)
    )
    for path, root in trees.items():
        if not path.startswith(game) or path == VRAM_MAP or holds_tests(path):
            continue
        module = path.removesuffix(".rs")
        if any(
            module == test or module.startswith(f"{test}/") for test in tested
        ):
            continue
        yield from vram_places(path, node=root)


def type_name(node: Node | None) -> str:
    if node is not None and node.type == "scoped_type_identifier":
        return spelling(node.child_by_field_name("name")).removeprefix("r#")
    return spelling(node).removeprefix("r#")


def raw_asset_type(node: Node) -> bool:
    if node.type in {"type_identifier", "scoped_type_identifier"}:
        return type_name(node) in ADDRESS_TYPES
    if node.type == "array_type":
        element = node.child_by_field_name("element")
        return (
            node.child_by_field_name("length") is None
            and type_name(element) in RAW_ELEMENTS
        ) or (element is not None and raw_asset_type(element))
    if node.type == "generic_type":
        return raw_asset_arguments(node)
    if node.type in {"tuple_type", "reference_type", "pointer_type"}:
        return any(raw_asset_type(part) for part in node.named_children)
    return False


def raw_asset_arguments(node: Node) -> bool:
    arguments = node.child_by_field_name("type_arguments")
    if arguments is None:
        return False
    types = code(arguments)[1:-1]
    element = next(iter(types), None)
    return (
        type_name(node.child_by_field_name("type")) == "Vec"
        and type_name(element) in RAW_ELEMENTS
    ) or any(raw_asset_type(part) for part in types)


def asset_structs(node: Node) -> Iterator[Node]:
    if node.type in COMMENTS or marked_test(node):
        return
    if node.type == "struct_item":
        yield node
    for part in node.named_children:
        yield from asset_structs(part)


def tuple_test(field: Node) -> bool:
    before = field.prev_named_sibling
    return marked_test(
        before
        if before is not None and before.type == "visibility_modifier"
        else field
    )


def asset_fields(struct: Node) -> Iterator[tuple[Node, Node]]:
    body = struct.child_by_field_name("body")
    if body is None:
        return
    if body.type == "ordered_field_declaration_list":
        yield from (
            (field, field)
            for field in body.children_by_field_name("type")
            if not tuple_test(field)
        )
        return
    for field in body.named_children:
        field_type = field.child_by_field_name("type")
        if field_type is not None and not marked_test(field):
            yield field, field_type


def raw_asset_fields(git_name: str, struct: Node) -> Iterator[Finding]:
    for field, field_type in asset_fields(struct):
        if not raw_asset_type(field_type):
            continue
        name = spelling(struct.child_by_field_name("name"))
        member = spelling(field.child_by_field_name("name"))
        owner = f"{name}.{member}" if member else name
        yield Finding(
            path=PurePosixPath(git_name),
            line=field.start_point.row + 1,
            rule="asset field",
            detail=f"{owner} stores raw transfer or address type {spelling(field_type)}",
        )


def asset_findings(trees: OrderedMapping[str, Node]) -> Iterator[Finding]:
    assets = FrozenOrderedDict.of_pairs(
        (path, root) for path, root in trees.items() if path.startswith(ASSETS)
    )
    tested = FrozenList.of(
        module
        for path, root in assets.items()
        for module in test_modules(path, root=root)
    )
    for path, root in assets.items():
        module = path.removesuffix(".rs")
        if holds_tests(path) or any(
            module == test or module.startswith(f"{test}/") for test in tested
        ):
            continue
        for struct in asset_structs(root):
            yield from raw_asset_fields(path, struct)


def debug_text(git_name: str, *, node: Node) -> Iterator[Finding]:
    if skipped(node):
        return
    if node.type in STRINGS and DEBUG.search(spelling(node)):
        detail = (
            f"{spelling(node)} formats with Debug; observe a value with"
            " `Observation::encoded` or an explicit name, and name an unforeseen"
            f" fault with `{FAILURE_TEXT}`"
        )
        yield Finding(
            path=PurePosixPath(git_name),
            line=node.start_point.row + 1,
            rule="replay Debug text",
            detail=detail,
        )
    for child in node.children:
        yield from debug_text(git_name, node=child)


def replay_findings(trees: OrderedMapping[str, Node]) -> Iterator[Finding]:
    replay = FrozenOrderedDict.of_pairs(
        (path, root)
        for path, root in trees.items()
        if path == f"{REPLAY}.rs" or path.startswith(f"{REPLAY}/")
    )
    tested = FrozenList.of(
        module
        for path, root in replay.items()
        for module in test_modules(path, root=root)
    )
    for path, root in replay.items():
        module = path.removesuffix(".rs")
        if holds_tests(path) or any(
            module == test or module.startswith(f"{test}/") for test in tested
        ):
            continue
        yield from debug_text(path, node=root)


def _finding_order(found: Finding) -> tuple[tuple[str, int], tuple[str, str]]:
    return (str(found.path), found.line), (found.rule, found.detail)


def video_findings(texts: OrderedMapping[str, str]) -> Iterator[Finding]:
    for path, text in texts.items():
        for write in writes(path, text):
            yield Finding(
                path=PurePosixPath(path),
                line=write.line,
                rule="video-write",
                detail=f"{write.kind} of Video.{write.field} outside the encoder or commit",
            )


def source_findings(texts: OrderedMapping[str, str]) -> FrozenList[Finding]:
    parser = Parser(RUST)
    trees = FrozenOrderedDict.of_pairs(
        (path, parser.parse(text.encode()).root_node)
        for path, text in texts.items()
    )
    return FrozenList.of(
        sorted(
            (
                *(
                    found
                    for path, root in trees.items()
                    for found in rust_findings(path, root=root)
                ),
                *asset_findings(trees),
                *replay_findings(trees),
                *vram_findings(trees),
                *video_findings(texts),
            ),
            key=_finding_order,
        )
    )


def workspace(graph: Graph) -> OrderedMapping[str, FrozenOrderedSet[str]]:
    members = FrozenOrderedDict.of_pairs(
        (node.id, node.name)
        for node in graph.nodes.values()
        if node.id in graph.members
    )
    return FrozenOrderedDict.of_pairs(
        (
            node.name,
            FrozenOrderedSet.of(
                name
                for target in node.edges
                if (name := members.get(target)) is not None
            ),
        )
        for node in graph.nodes.values()
        if node.id in members
    )


@final
@record
class RegistryScope:
    roots: FrozenList[str]
    packages: FrozenOrderedDict[str, str]
    tests: FrozenList[str] = FrozenList()
    via: str | None = None


def unapproved_registry(
    package: Resolved,
    *,
    root: str,
    dependencies: OrderedSequence[Resolved],
    building: OrderedSet[str],
    approved: OrderedMapping[str, RegistryScope],
) -> bool:
    scope = approved.get(package.name)
    return (
        package.source != CRATES_IO
        or scope is None
        or (
            root not in scope.roots
            and (root not in scope.tests or package.id in building)
            and (
                scope.via is None
                or any(
                    parent.name != scope.via or parent.source != CRATES_IO
                    for parent in dependencies
                    if package.id in parent.edges
                )
            )
        )
    )


def app_package(package: Resolved) -> bool:
    return package.name == "app" or (
        package.path is not None
        and PurePosixPath(package.path).is_relative_to(APP_ROOT)
    )


def front_end_findings(
    graph: Graph,
    *,
    approved: OrderedMapping[str, RegistryScope],
) -> Iterator[Finding]:
    for root in graph.nodes.values():
        if root.id not in graph.members or root.name not in PROTECTED_CRATES:
            continue
        path = PurePosixPath(root.path or f"crates/{root.name}") / "Cargo.toml"
        names = FrozenOrderedSet(root.name)
        dependencies = FrozenList.of(
            closure(graph, names=names, kinds=DEPENDENCY_KINDS)
        )
        building: FrozenOrderedSet[str] = FrozenOrderedSet.of(
            package.id
            for package in closure(graph, names=names, kinds=BUILD_KINDS)
        )
        yield from (
            Finding(
                path=path,
                line=0,
                rule="front-end dependency boundary",
                detail=f"{root.name} reaches unapproved package {package.id}",
            )
            for package in dependencies
            if (
                app_package(package)
                if package.id in graph.members
                else unapproved_registry(
                    package,
                    root=root.name,
                    dependencies=dependencies,
                    building=building,
                    approved=approved,
                )
            )
        )


def inventory_findings(
    graph: Graph,
    *,
    table: OrderedMapping[str, FrozenOrderedSet[str]],
) -> FrozenList[Finding]:
    expected = workspace(graph)
    path, rule = LEDGER, "crate inventory"
    return FrozenList(
        *(
            Finding(
                path=PurePosixPath(path),
                line=0,
                rule=rule,
                detail=f"missing row for {name}",
            )
            for name in expected
            if name not in table
        ),
        *(
            Finding(
                path=PurePosixPath(path),
                line=0,
                rule=rule,
                detail=f"{name} is missing {dependency}",
            )
            for name, used in expected.items()
            for dependency in used - table.get(name, used)
        ),
        *(
            Finding(
                path=PurePosixPath(path),
                line=0,
                rule=rule,
                detail=f"{name} has stale dependency {dependency}",
            )
            for name, used in expected.items()
            for dependency in table.get(name, used) - used
        ),
        *(
            Finding(
                path=PurePosixPath(path),
                line=0,
                rule=rule,
                detail=f"stale row for {name}",
            )
            for name in table
            if name not in expected
        ),
    )


def her_finding(path: PurePosixPath, *, line: int, name: str) -> Finding:
    return Finding(
        path=path,
        line=line,
        rule=HER_RULE,
        detail=f"{name}: {HER_NAME_DETAIL}",
    )


def catalogue_name(fenced: Fenced) -> str | None:
    entry = (
        CATALOGUE_ENTRY.fullmatch(fenced.line)
        if outside_fences(fenced)
        else None
    )
    return entry.group(1) if entry else None


def catalogue_findings(spec: PurePosixPath, *, text: str) -> Iterator[Finding]:
    lines = (line.strip() for line in text.splitlines())
    fenced = accumulate(lines, after_fences, initial=Fenced(line="", fences=0))
    names = map(catalogue_name, islice(fenced, 1, None))
    return (
        her_finding(spec, line=number, name=name)
        for number, name in enumerate(names, start=1)
        if name is not None and names_her(name)
    )


def fault_findings(text: str) -> Iterator[Finding]:
    return (
        her_finding(
            PurePosixPath(MANIFEST), line=number, name=found.group("name")
        )
        for number, line in enumerate(text.splitlines(), start=1)
        if (found := FAULT_NAME.fullmatch(line.strip()))
        and names_her(found.group("name"))
    )
