from dataclasses import dataclass
lazy from collections.abc import Iterator

import tree_sitter_rust
from ordered import FrozenList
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
    visible_line: int | None


@dataclass(frozen=True, slots=True)
class RustSyntax:
    has_error: bool
    functions: FrozenList[RustFunction]


def span(node: Node | None) -> Span | None:
    return None if node is None else Span(node.start_byte, node.end_byte)


def child(node: Node | None, kind: str) -> Node | None:
    if node is None:
        return None
    return next((found for found in node.children if found.type == kind), None)


def opening_comment_line(node: Node, body: Node | None) -> int | None:
    if child(node, "visibility_modifier") is None or body is None:
        return None
    first = next(iter(body.named_children), None)
    if first is None or first.type != "line_comment":
        return None
    return first.start_point.row + 1


def function(source: bytes, node: Node) -> RustFunction:
    name = node.child_by_field_name("name")
    body = node.child_by_field_name("body")
    keyword = child(node, "fn")
    public = child(node, "visibility_modifier") is not None
    return RustFunction(
        Span(node.start_byte, node.end_byte),
        span(body),
        ""
        if name is None
        else source[name.start_byte : name.end_byte].decode(),
        span(child(child(node, "function_modifiers"), "const")),
        opening_comment_line(node, body),
        keyword.start_point.row + 1 if public and keyword is not None else None,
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


def rust_tokens(src: str) -> list[str]:
    source = src.encode()
    pending = [Parser(RUST).parse(source).root_node]
    tokens: list[str] = []
    while pending:
        node = pending.pop()
        if node.type in {"line_comment", "block_comment", "char_literal"}:
            continue
        if node.type in {"string_literal", "raw_string_literal"}:
            tokens.append('""')
        elif node.child_count:
            pending.extend(reversed(node.children))
        else:
            text = source[node.start_byte : node.end_byte].decode()
            if text:
                tokens.extend(
                    text
                    if text in {"::", "..", "..=", "=>", "&&", "||", "<<", ">>"}
                    else (text,)
                )
    return tokens


def mirror_functions(
    source: bytes, line_offset: int = 0
) -> Iterator[tuple[int, str, str]]:
    root = Parser(RUST).parse(source).root_node
    pending = [root]
    while pending:
        node = pending.pop()
        if node.type == "function_item":
            item = function(source, node)
            if item.visible_line is not None and item.body is not None:
                body = source[item.body.start : item.body.end].decode()
                yield item.visible_line + line_offset, item.name, body
        if node.type == "token_tree":
            fragment = source[node.start_byte : node.end_byte]
            if b"fn" in fragment and len(fragment) < len(source):
                yield from mirror_functions(
                    fragment, line_offset + node.start_point.row
                )
        else:
            pending.extend(reversed(node.children))
