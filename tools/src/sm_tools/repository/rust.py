from dataclasses import dataclass
lazy from collections.abc import Iterator

import tree_sitter_rust
from ordered.types import FrozenList, FrozenOrderedSet
from tree_sitter import Language, Node, Parser

RUST = Language(tree_sitter_rust.language())


@dataclass(frozen=True, slots=True)
class Span:
    start: int
    end: int


@dataclass(frozen=True, slots=True)
class RustFunction:
    span: Span
    body: Span | None
    name: str
    const: Span | None
    opening_comment_line: int | None


@dataclass(frozen=True, slots=True)
class RustSyntax:
    has_error: bool
    functions: FrozenList[RustFunction]


def span(node: Node | None) -> Span | None:
    return Span(node.start_byte, node.end_byte) if node is not None else None


def child(node: Node | None, kind: str) -> Node | None:
    children = node.children if node is not None else ()
    return next((found for found in children if found.type == kind), None)


def opening_comment_line(node: Node, body: Node | None) -> int | None:
    match child(node, "visibility_modifier"), body:
        case Node(), Node(named_children=[first, *_]) if (
            first.type == "line_comment"
        ):
            return first.start_point.row + 1
        case _:
            return None


def function(source: bytes, node: Node) -> RustFunction:
    name = node.child_by_field_name("name")
    body = node.child_by_field_name("body")
    return RustFunction(
        Span(node.start_byte, node.end_byte),
        span(body),
        source[name.start_byte : name.end_byte].decode()
        if name is not None
        else "",
        span(child(child(node, "function_modifiers"), "const")),
        opening_comment_line(node, body),
    )


def functions(source: bytes, root: Node) -> FrozenList[RustFunction]:
    found: list[RustFunction] = []
    pending = [root]
    while pending:
        node = pending.pop()
        if node.type == "function_item":
            found.append(function(source, node))
        pending.extend(reversed(node.children))
    return FrozenList(found)


def parse(source: bytes) -> RustSyntax:
    tree = Parser(RUST).parse(source)
    return RustSyntax(
        tree.root_node.has_error, functions(source, tree.root_node)
    )


def visible_opening_comment_lines(syntax: RustSyntax) -> Iterator[int]:
    enclosing_function_end = 0
    for function in syntax.functions:
        line = function.opening_comment_line
        if line is not None and function.span.start >= enclosing_function_end:
            enclosing_function_end = function.span.end
            yield line


SKIPPED = FrozenOrderedSet(("line_comment", "block_comment", "char_literal"))
STRINGS = FrozenOrderedSet(("string_literal", "raw_string_literal"))
SPLIT = FrozenOrderedSet(("::", "..", "..=", "=>", "&&", "||", "<<", ">>"))


def leaf_tokens(text: str) -> FrozenList[str]:
    if text in SPLIT:
        return FrozenList(text)
    return FrozenList((text,) if text else ())


def expanded(
    node: Node, source: bytes
) -> tuple[FrozenList[Node], FrozenList[str]]:
    if node.type in SKIPPED:
        return FrozenList(), FrozenList()
    if node.type in STRINGS:
        return FrozenList(), FrozenList(('""',))
    if node.child_count:
        return FrozenList(reversed(node.children)), FrozenList()
    return FrozenList(), leaf_tokens(
        source[node.start_byte : node.end_byte].decode()
    )


def rust_tokens(src: str) -> list[str]:
    source = src.encode()
    pending = [Parser(RUST).parse(source).root_node]
    tokens: list[str] = []
    while pending:
        children, found = expanded(pending.pop(), source)
        pending.extend(children)
        tokens.extend(found)
    return tokens
