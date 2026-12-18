from collections.abc import Iterator
from typing import Final, final

from std.collections import FrozenOrderedSet, ReadableSequence
from std.record import record
from tree_sitter import Node, Parser

from sm_tools.repository.core.rust import RUST, Walk, descendants, holds_tests

PHYSICAL: Final = FrozenOrderedSet(("memory", "committed", "dma"))
ACCESS: Final = FrozenOrderedSet(("dma_mut", "dma_parts", "with_snapshot"))
ASSIGNMENTS: Final = FrozenOrderedSet(
    (
        "assignment_expression",
        "compound_assignment_expr",
    )
)
PROJECTIONS: Final = FrozenOrderedSet(
    (
        "index_expression",
        "parenthesized_expression",
        "unary_expression",
        "reference_expression",
    )
)
MUTATING_METHODS: Final = FrozenOrderedSet(
    (
        "append",
        "clear",
        "clone_from",
        "copy_within",
        "drain",
        "extend",
        "fill",
        "fill_with",
        "first_mut",
        "get_mut",
        "insert",
        "iter_mut",
        "last_mut",
        "pop",
        "push",
        "remove",
        "resize",
        "retain",
        "rotate_left",
        "rotate_right",
        "sort",
        "swap",
        "swap_remove",
        "truncate",
        "write",
    )
)
MUTATING_PREFIXES: Final = (
    "clear_",
    "copy_",
    "replace_",
    "reset_",
    "set_",
    "write_",
)
SOURCE: Final = "crates/game/src/"
STORAGE: Final = f"{SOURCE}state/video.rs"
STORAGE_METHODS: Final = FrozenOrderedSet(("fn dma_mut", "fn dma_parts"))
STORAGE_FIELDS: Final = FrozenOrderedSet(("self.dma", "self.memory"))


@final
@record
class Write:
    line: int
    kind: str
    field: str


def word(node: Node | None) -> str:
    raw = node.text if node is not None else None
    return raw.decode() if raw is not None else ""


def physical(node: Node | None) -> str:
    if node is None:
        return ""
    if node.type == "field_expression":
        field = word(node.child_by_field_name("field"))
        if field in PHYSICAL:
            return field
        return physical(node.child_by_field_name("value"))
    if node.type == "call_expression":
        function = node.child_by_field_name("function")
        if function is not None and function.type == "field_expression":
            return physical(function)
    if node.type in PROJECTIONS:
        return physical(next(iter(node.named_children), None))
    return ""


def storage_accessor(
    path: str, node: Node, *, items: ReadableSequence[str]
) -> bool:
    return (
        path == STORAGE
        and node.type == "reference_expression"
        and "impl Video" in items
        and any(item in STORAGE_METHODS for item in items)
        and word(node.child_by_field_name("value")) in STORAGE_FIELDS
    )


def mutable(node: Node) -> bool:
    return any(
        child.type == "mutable_specifier" for child in node.named_children
    )


def binding(node: Node) -> tuple[str, str]:
    if node.type == "let_declaration":
        return mutable_alias(node)
    if node.type == "field_pattern":
        return destructure(node)
    return "", ""


def mutable_alias(node: Node) -> tuple[str, str]:
    pattern = node.child_by_field_name("pattern")
    if (
        pattern is not None
        and pattern.type == "ref_pattern"
        and any(child.type == "mut_pattern" for child in pattern.named_children)
    ):
        return "mutable alias", physical(node.child_by_field_name("value"))
    return "", ""


def destructure(node: Node) -> tuple[str, str]:
    pattern = node.parent
    if pattern is not None:
        *_, type_name = word(pattern.child_by_field_name("type")).rsplit(
            "::", 1
        )
        if type_name != "Video":
            return "", ""
        name = word(node.child_by_field_name("name"))
        if name in PHYSICAL:
            return "destructure", name
    return "", ""


def call(node: Node) -> tuple[str, str]:
    function = node.child_by_field_name("function")
    if function is None or function.type != "field_expression":
        return "", ""
    method = word(function.child_by_field_name("field"))
    if method in ACCESS:
        return "write access", method
    if (
        method in MUTATING_METHODS
        or method.startswith(MUTATING_PREFIXES)
        or method.endswith("_mut")
    ):
        return "mutating method", physical(
            function.child_by_field_name("value")
        )
    return "", ""


def operation(node: Node) -> tuple[str, str]:
    match node.type:
        case kind if kind in ASSIGNMENTS:
            return "assignment", physical(node.child_by_field_name("left"))
        case "reference_expression" if mutable(node):
            return "mutable borrow", physical(node.child_by_field_name("value"))
        case "let_declaration" | "field_pattern":
            return binding(node)
        case "call_expression":
            return call(node)
        case "scoped_identifier":
            name = word(node.child_by_field_name("name"))
            if name in ACCESS:
                return "write access", name
        case _:
            pass
    return "", ""


def writes(path: str, text: str) -> Iterator[Write]:
    if (
        not path.startswith(SOURCE)
        or path.startswith(f"{SOURCE}exact/")
        or path == f"{SOURCE}commit.rs"
        or holds_tests(path)
    ):
        return
    source = text.encode()
    root = Parser(RUST).parse(source).root_node
    for node, items in descendants(root, mode=Walk.PRODUCTION, source=source):
        kind, field = operation(node)
        if field and not storage_accessor(path, node, items=items):
            yield Write(line=node.start_point.row + 1, kind=kind, field=field)
