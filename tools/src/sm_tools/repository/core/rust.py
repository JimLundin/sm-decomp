import re
from enum import Enum, auto
from itertools import accumulate, dropwhile, pairwise, takewhile
from pathlib import PurePosixPath
from typing import Final, final
lazy from collections.abc import Callable, Iterator, Sequence

import tree_sitter_rust
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from tree_sitter import Language, Node, Parser

RUST: Final = Language(tree_sitter_rust.language())


@final
@record
class Span:
    start: int
    end: int


@final
@record
class RustFunction:
    span: Span
    body: Span | None
    name: str
    const: Span | None
    opening_comment_line: int | None


@final
@record
class RustSyntax:
    has_error: bool
    functions: FrozenList[RustFunction]


def span(node: Node | None) -> Span | None:
    return (
        Span(start=node.start_byte, end=node.end_byte)
        if node is not None
        else None
    )


def child(node: Node | None, *, kind: str) -> Node | None:
    children = node.children if node is not None else ()
    return next((found for found in children if found.type == kind), None)


def opening_comment_line(node: Node, *, body: Node | None) -> int | None:
    match child(node, kind="visibility_modifier"), body:
        case Node(), Node(named_children=[first, *_]) if (
            first.type == "line_comment"
        ):
            return first.start_point.row + 1
        case _:
            return None


def function(node: Node, *, source: bytes) -> RustFunction:
    name = node.child_by_field_name("name")
    body = node.child_by_field_name("body")
    return RustFunction(
        span=Span(start=node.start_byte, end=node.end_byte),
        body=span(body),
        name=source[name.start_byte : name.end_byte].decode()
        if name is not None
        else "",
        const=span(child(child(node, kind="function_modifiers"), kind="const")),
        opening_comment_line=opening_comment_line(node, body=body),
    )


@final
@record
class Branch[T]:
    siblings: Sequence[T]
    index: int
    parent: "Branch[T] | None" = None

    def current(self) -> T:
        return self.siblings[self.index]

    def following(self) -> "Branch[T] | None":
        index = self.index + 1
        if index == len(self.siblings):
            return self.parent
        return Branch(siblings=self.siblings, index=index, parent=self.parent)


def next_branch[T](
    branch: Branch[T] | None, *, children: Callable[[T], Sequence[T]]
) -> Branch[T] | None:
    if branch is None:
        return None
    following = branch.following()
    nested = children(branch.current())
    if not nested:
        return following
    return Branch(siblings=nested, index=0, parent=following)


def descendants[T](
    root: T, *, limit: int, children: Callable[[T], Sequence[T]]
) -> Iterator[T]:
    branches = accumulate(
        range(limit - 1),
        lambda branch, _: next_branch(branch, children=children),
        initial=Branch(siblings=(root,), index=0),
    )
    for branch in branches:
        if branch is None:
            return
        yield branch.current()


def functions(root: Node, *, source: bytes) -> FrozenList[RustFunction]:
    return FrozenList(
        function(node, source=source)
        for node in descendants(
            root,
            limit=root.descendant_count,
            children=lambda node: node.children,
        )
        if node.type == "function_item"
    )


def parse(source: bytes) -> RustSyntax:
    tree = Parser(RUST).parse(source)
    return RustSyntax(
        has_error=tree.root_node.has_error,
        functions=functions(tree.root_node, source=source),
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


type Visible = tuple[int, int | None]


def visible_after(state: Visible, function: RustFunction) -> Visible:
    enclosing_function_end, _ = state
    line = function.opening_comment_line
    if line is None or function.span.start < enclosing_function_end:
        return enclosing_function_end, None
    return function.span.end, line


def visible_opening_comment_lines(syntax: RustSyntax) -> Iterator[int]:
    states = accumulate(syntax.functions, visible_after, initial=(0, None))
    return (line for _, line in states if line is not None)


COMMENTS: Final = FrozenOrderedSet(("line_comment", "block_comment"))
SKIPPED: Final = COMMENTS | FrozenOrderedSet(("char_literal",))
STRINGS: Final = FrozenOrderedSet(("string_literal", "raw_string_literal"))


def in_tests(path: str) -> bool:
    file = PurePosixPath(path)
    return "tests" in file.parts[:-1] or file.name == "tests.rs"


def holds_tests(path: str) -> bool:
    return in_tests(path) or path.endswith("_tests.rs")


TEST_ATTRIBUTES: Final = FrozenOrderedSet(("#[test]", "#[cfg(test)]"))
OPAQUE: Final = SKIPPED | STRINGS
BESIDE_ITEMS: Final = COMMENTS | FrozenOrderedSet(("attribute_item",))
ITEM_KEYWORDS: Final[FrozenOrderedDict[str, str]] = FrozenOrderedDict((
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
IMPL_END: Final = FrozenOrderedSet(("declaration_list", "where_clause", ";"))
WORD: Final = re.compile(r"[\w']")


@final
@record
class Leaf:
    kind: str
    text: str
    parent: str
    item: str
    line: int
    span: Span


def text_of(node: Node, *, source: bytes) -> str:
    return source[node.start_byte : node.end_byte].decode()


def header_tokens(node: Node, *, source: bytes) -> FrozenList[str]:
    if node.type in OPAQUE:
        return FrozenList()
    if node.type == "lifetime":
        return FrozenList(("'_",))
    if not node.child_count:
        return FrozenList((text_of(node, source=source),))
    return FrozenList(
        token
        for part in node.children
        for token in header_tokens(part, source=source)
    )


def spoken(tokens: Sequence[str]) -> str:
    return "".join(
        f" {token}" if WORD.match(before) and WORD.match(token) else token
        for before, token in pairwise(("", *tokens))
    )


def impl_name(node: Node, *, source: bytes) -> str:
    before_end = takewhile(
        lambda part: part.type not in IMPL_END, node.children
    )
    header = FrozenList(dropwhile(lambda part: part.type != "impl", before_end))
    return spoken(
        FrozenList(
            token
            for part in header
            for token in header_tokens(part, source=source)
        )
    )


def item_name(node: Node, *, source: bytes) -> str | None:
    if node.type == "impl_item":
        return impl_name(node, source=source)
    keyword = ITEM_KEYWORDS.get(node.type)
    found = child(node, kind=keyword) if keyword else None
    name = found.next_sibling if found else None
    return f"{keyword} {text_of(name, source=source)}" if name else None


def test_attribute(node: Node, *, source: bytes) -> bool:
    spelt = "".join(text_of(node, source=source).split())
    return node.type == "attribute_item" and spelt in TEST_ATTRIBUTES


@final
@record
class Kept:
    test_next: bool
    part: Node | None = None


def kept_after(state: Kept, marked: tuple[Node, bool]) -> Kept:
    part, attribute = marked
    if attribute:
        return Kept(test_next=True)
    if state.test_next and part.type not in BESIDE_ITEMS:
        return Kept(test_next=False)
    return Kept(test_next=state.test_next, part=part)


def production_children(node: Node, *, source: bytes) -> FrozenList[Node]:
    marked = (
        (part, test_attribute(part, source=source)) for part in node.children
    )
    return FrozenList(
        part
        for kept in accumulate(
            marked, kept_after, initial=Kept(test_next=False)
        )
        if (part := kept.part) is not None
    )


def leaf(node: Node, *, source: bytes, items: Sequence[str]) -> Leaf:
    return Leaf(
        kind=node.type,
        text=text_of(node, source=source),
        parent=node.parent.type if node.parent else "",
        item="::".join(items),
        line=node.start_point.row + 1,
        span=Span(start=node.start_byte, end=node.end_byte),
    )


@final
@record
class NamedNode:
    node: Node
    items: Sequence[str]


def named_children(
    parent: NamedNode, *, source: bytes
) -> FrozenList[NamedNode]:
    node = parent.node
    if node.type in OPAQUE or not node.child_count:
        return FrozenList()
    name = item_name(node, source=source)
    items = FrozenList((*parent.items, name)) if name else parent.items
    return FrozenList(
        NamedNode(node=part, items=items)
        for part in production_children(node, source=source)
    )


def production_leaves(source: bytes) -> FrozenList[Leaf]:
    root = Parser(RUST).parse(source).root_node
    found = descendants(
        NamedNode(node=root, items=()),
        limit=root.descendant_count,
        children=lambda node: named_children(node, source=source),
    )
    return FrozenList(
        leaf(row.node, source=source, items=row.items)
        for row in found
        if row.node.type not in OPAQUE and not row.node.child_count
    )


class Kind(Enum):
    WORD = auto()
    NUM = auto()
    FIELD = auto()
    LIT = auto()
    LIFE = auto()
    OPEN = auto()
    CLOSE = auto()
    PUNCT = auto()


@final
@record
class Token:
    kind: Kind
    text: str
    line: int


WHOLE: Final = FrozenOrderedSet((
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "lifetime",
    "label",
    "integer_literal",
    "float_literal",
    "metavariable",
))
IDENT: Final = re.compile(r"\w+")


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
    kind: str, *, text: str, line: int, after_dot: bool
) -> FrozenList[Token]:
    match kind:
        case "string_literal" | "raw_string_literal" | "char_literal":
            return FrozenList((Token(kind=Kind.LIT, text=text, line=line),))
        case "lifetime" | "label":
            return FrozenList((Token(kind=Kind.LIFE, text=text, line=line),))
        case "integer_literal" | "float_literal":
            number = Kind.FIELD if after_dot else Kind.NUM
            return FrozenList((Token(kind=number, text=text, line=line),))
        case "metavariable":
            return FrozenList((
                Token(kind=Kind.PUNCT, text="$", line=line),
                Token(kind=Kind.WORD, text=text.removeprefix("$"), line=line),
            ))
        case _ if text.endswith("!") and IDENT.fullmatch(text[:-1]):
            return FrozenList((
                Token(kind=Kind.WORD, text=text[:-1], line=line),
                Token(kind=Kind.PUNCT, text="!", line=line),
            ))
        case _:
            return FrozenList(
                (Token(kind=leaf_kind(text), text=text, line=line),)
                if text
                else ()
            )


def token_children(node: Node) -> Sequence[Node]:
    if node.type in COMMENTS or node.type in WHOLE:
        return ()
    return node.children


def token_nodes(root: Node) -> Iterator[Node]:
    return (
        node
        for node in descendants(
            root, limit=root.descendant_count, children=token_children
        )
        if node.type not in COMMENTS
        and (not node.child_count or node.type in WHOLE)
    )


@final
@record
class Typed:
    before: str
    found: FrozenList[Token]


@final
@record
class Piece:
    kind: str
    text: str
    line: int


def typed_after(state: Typed, piece: Piece) -> Typed:
    found = typed_leaf(
        piece.kind,
        text=piece.text,
        line=piece.line,
        after_dot=state.before == ".",
    )
    last = next(reversed(found), None)
    return Typed(
        before=last.text if last is not None else state.before, found=found
    )


def typed_tokens(src: str) -> FrozenList[Token]:
    source = src.encode()
    root = Parser(RUST).parse(source).root_node
    pieces = (
        Piece(
            kind=node.type,
            text=source[node.start_byte : node.end_byte].decode(),
            line=node.start_point.row + 1,
        )
        for node in token_nodes(root)
    )
    typed = accumulate(
        pieces, typed_after, initial=Typed(before="", found=FrozenList())
    )
    return FrozenList(token for step in typed for token in step.found)
