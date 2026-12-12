import re
from dataclasses import dataclass
from enum import Enum, auto
lazy from collections.abc import Iterator, Sequence

import tree_sitter_rust
from ordered.types import FrozenList, FrozenOrderedDict, FrozenOrderedSet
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


def top_level_modules(src: str) -> FrozenOrderedSet[str]:
    source = src.encode()
    root = Parser(RUST).parse(source).root_node
    return FrozenOrderedSet(
        source[name.start_byte : name.end_byte].decode()
        for node in root.children
        if node.type == "mod_item"
        and (name := node.child_by_field_name("name")) is not None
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


TEST_ATTRIBUTES = FrozenOrderedSet(("#[test]", "#[cfg(test)]"))
OPAQUE = SKIPPED | STRINGS
BESIDE_ITEMS = FrozenOrderedSet((
    "line_comment",
    "block_comment",
    "attribute_item",
))
ITEM_KEYWORDS: FrozenOrderedDict[str, str] = FrozenOrderedDict((
    ("function_item", "fn"),
    ("function_signature_item", "fn"),
    ("const_item", "const"),
    ("static_item", "static"),
    ("struct_item", "struct"),
    ("enum_item", "enum"),
    ("union_item", "union"),
    ("trait_item", "trait"),
    ("mod_item", "mod"),
    ("type_item", "type"),
    ("associated_type", "type"),
))
IMPL_END = FrozenOrderedSet(("declaration_list", "where_clause", ";"))
WORD = re.compile(r"[\w']")


@dataclass(frozen=True, slots=True)
class Leaf:
    kind: str
    text: str
    parent: str
    item: str
    line: int
    span: Span


def text_of(source: bytes, node: Node) -> str:
    return source[node.start_byte : node.end_byte].decode()


def header_tokens(source: bytes, node: Node) -> FrozenList[str]:
    if node.type in OPAQUE:
        return FrozenList()
    if node.type == "lifetime":
        return FrozenList(("'_",))
    if not node.child_count:
        return FrozenList((text_of(source, node),))
    return FrozenList(
        token for part in node.children for token in header_tokens(source, part)
    )


def spoken(tokens: Sequence[str]) -> str:
    return "".join(
        f" {token}" if WORD.match(before) and WORD.match(token) else token
        for before, token in zip(("", *tokens), tokens, strict=False)
    )


def impl_name(source: bytes, node: Node) -> str:
    header: list[Node] = []
    for part in node.children:
        if part.type in IMPL_END:
            break
        if header or part.type == "impl":
            header.append(part)
    return spoken(
        FrozenList(
            token for part in header for token in header_tokens(source, part)
        )
    )


def item_name(source: bytes, node: Node) -> str | None:
    if node.type == "impl_item":
        return impl_name(source, node)
    keyword = ITEM_KEYWORDS.get(node.type)
    found = child(node, keyword) if keyword else None
    name = found.next_sibling if found else None
    return f"{keyword} {text_of(source, name)}" if name else None


def test_attribute(source: bytes, node: Node) -> bool:
    spelt = "".join(text_of(source, node).split())
    return node.type == "attribute_item" and spelt in TEST_ATTRIBUTES


def production_children(source: bytes, node: Node) -> FrozenList[Node]:
    kept: list[Node] = []
    test_next = False
    for part in node.children:
        if test_attribute(source, part):
            test_next = True
        elif test_next and part.type not in BESIDE_ITEMS:
            test_next = False
        else:
            kept.append(part)
    return FrozenList(kept)


def inside(
    source: bytes, node: Node, items: FrozenList[str]
) -> FrozenList[tuple[Node, FrozenList[str]]]:
    name = item_name(source, node)
    inner = FrozenList((*items, name)) if name else items
    return FrozenList(
        (part, inner) for part in reversed(production_children(source, node))
    )


def leaf(source: bytes, node: Node, items: FrozenList[str]) -> Leaf:
    return Leaf(
        node.type,
        text_of(source, node),
        node.parent.type if node.parent else "",
        "::".join(items),
        node.start_point.row + 1,
        Span(node.start_byte, node.end_byte),
    )


def production_leaves(source: bytes) -> FrozenList[Leaf]:
    root = Parser(RUST).parse(source).root_node
    pending: list[tuple[Node, FrozenList[str]]] = [(root, FrozenList())]
    leaves: list[Leaf] = []
    while pending:
        node, items = pending.pop()
        if node.type in OPAQUE:
            continue
        if node.child_count:
            pending.extend(inside(source, node, items))
        else:
            leaves.append(leaf(source, node, items))
    return FrozenList(leaves)


class Kind(Enum):
    WORD = auto()
    NUM = auto()
    FIELD = auto()
    LIT = auto()
    LIFE = auto()
    OPEN = auto()
    CLOSE = auto()
    PUNCT = auto()


@dataclass(frozen=True, slots=True)
class Token:
    kind: Kind
    text: str
    line: int


WHOLE = FrozenOrderedSet((
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "lifetime",
    "label",
    "integer_literal",
    "float_literal",
    "metavariable",
))
COMMENTS = FrozenOrderedSet(("line_comment", "block_comment"))
IDENT = re.compile(r"\w+")


def leaf_kind(text: str) -> Kind:
    match text:
        case "(" | "[" | "{":
            return Kind.OPEN
        case ")" | "]" | "}":
            return Kind.CLOSE
        case _ if IDENT.fullmatch(text):
            return Kind.WORD
        case _:
            return Kind.PUNCT


def typed_leaf(
    kind: str, text: str, line: int, previous: Token | None
) -> FrozenList[Token]:
    match kind:
        case "string_literal" | "raw_string_literal" | "char_literal":
            return FrozenList((Token(Kind.LIT, text, line),))
        case "lifetime" | "label":
            return FrozenList((Token(Kind.LIFE, text, line),))
        case "integer_literal" | "float_literal":
            field = previous is not None and previous.text == "."
            number = Kind.FIELD if field else Kind.NUM
            return FrozenList((Token(number, text, line),))
        case "metavariable":
            return FrozenList((
                Token(Kind.PUNCT, "$", line),
                Token(Kind.WORD, text.removeprefix("$"), line),
            ))
        case _ if text.endswith("!") and IDENT.fullmatch(text[:-1]):
            return FrozenList((
                Token(Kind.WORD, text[:-1], line),
                Token(Kind.PUNCT, "!", line),
            ))
        case _:
            return FrozenList(
                (Token(leaf_kind(text), text, line),) if text else ()
            )


def typed_tokens(src: str) -> FrozenList[Token]:
    source = src.encode()
    pending = [Parser(RUST).parse(source).root_node]
    tokens: list[Token] = []
    previous: Token | None = None
    while pending:
        node = pending.pop()
        if node.type in COMMENTS:
            continue
        if node.child_count and node.type not in WHOLE:
            pending.extend(reversed(node.children))
            continue
        found = typed_leaf(
            node.type,
            source[node.start_byte : node.end_byte].decode(),
            node.start_point.row + 1,
            previous,
        )
        tokens.extend(found)
        previous = next(reversed(found), previous)
    return FrozenList(tokens)
