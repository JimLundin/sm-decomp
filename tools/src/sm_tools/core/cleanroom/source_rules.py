from enum import Enum, auto
from functools import partial
from itertools import accumulate, chain, pairwise
from pathlib import PurePosixPath
from typing import Final, assert_never, final
lazy from collections.abc import Callable, Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
    OrderedSet,
)
from std.record import record

from sm_tools.core.cleanroom.tokens import (
    Jump,
    Toks,
    attribute_at,
    cfg_test_at,
    literal_path,
)
from sm_tools.core.repository.rust import Kind


class Region(Enum):
    LOGIC = auto()
    DATA = auto()
    TYPES = auto()
    ATTR = auto()
    TEST = auto()


@final
@record
class Hit:
    tag: str
    detail: str


@final
@record
class LiteralInclude:
    path: PurePosixPath
    literal: str
    text: bool


@final
@record
class OtherInclude:
    call: str


type Include = LiteralInclude | OtherInclude


@final
@record
class Source:
    hits: FrozenList[Hit]
    includes: FrozenList[Include]
    vector_reads: FrozenList[str | None]


INCLUDES: Final = FrozenOrderedSet(("include", "include_str"))
READERS: Final = FrozenOrderedSet(("include", "include_str", "include_bytes"))
VECTOR_TYPES: Final = FrozenOrderedSet(("NonEmpty", "Indexed"))
VECTOR_LOADERS: Final = FrozenOrderedSet((
    "read",
    "companion",
    "load",
    "load_vectors",
))
CASE_HELPERS: Final = FrozenOrderedSet((
    "for_each_case",
    "check_cases",
    "case_result",
    "check_source",
))
SPEC_READERS: Final = FrozenOrderedSet((
    "entries",
    "check",
    "cited",
    "cut_vectors",
))
LINT_LEVELS: Final = FrozenOrderedSet(("allow", "expect", "warn"))
ITEM_ENDS: Final = FrozenOrderedSet(("pub", "mut"))
TYPE_ITEMS: Final = FrozenOrderedSet(("struct", "enum", "union", "type"))
VALUE_ITEMS: Final = FrozenOrderedSet(("const", "static"))
NOT_VALUES: Final = FrozenOrderedSet(("fn", "unsafe", "extern"))
LOCAL_FOLLOWERS: Final = FrozenOrderedSet(("(", "::", ":"))
GROUP_STARTS: Final = FrozenOrderedSet(("{", ","))
UNIMPORTED: Final = FrozenOrderedSet(("self", "as"))
BOOLEANS: Final = FrozenOrderedSet(("true", "false"))
STD: Final = FrozenOrderedSet(("std", "core", "alloc"))
KEYWORDS: Final = FrozenOrderedSet((
    "as",
    "async",
    "await",
    "break",
    "const",
    "continue",
    "dyn",
    "else",
    "enum",
    "extern",
    "fn",
    "for",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "pub",
    "ref",
    "return",
    "static",
    "struct",
    "trait",
    "type",
    "union",
    "unsafe",
    "use",
    "where",
    "while",
    "yield",
))
SUFFIXES: Final = FrozenList((
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "isize",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "usize",
))
FLOATS: Final = FrozenList(("f32", "f64"))
RADIX_PREFIXES: Final = ("0x", "0o", "0b")
LOCAL_STARTS: Final = FrozenOrderedSet("abcdefghijklmnopqrstuvwxyz_")
SMALL: Final = FrozenOrderedSet(("", "1"))
CFG_TEST_LENGTH: Final = 7
SUPPRESSES: Final = "suppresses a lint the workspace denies"
THROUGH_ENUM: Final = "(name a variant through its enum)"
MIN_LOOKUP_ROWS: Final = 2


def check(toks: Toks, *, test_file: bool, denied: OrderedSet[str]) -> Source:
    return Source(
        hits=FrozenList((
            *renames(toks),
            *lints(
                toks, region=regions(toks), test_file=test_file, denied=denied
            ),
        )),
        includes=FrozenList(includes(toks)),
        vector_reads=FrozenList(vector_reads(toks)),
    )


def std_group_renamed(toks: Toks, *, at: int) -> bool:
    return any(
        toks.text(index - 1) in GROUP_STARTS
        and toks.text(index) == "self"
        and toks.text(index + 1) == "as"
        for index in toks.indices(at + 3, end=toks.after_group(at + 2))
    )


def statement_end(toks: Toks, *, at: int) -> int:
    return next(
        (index for index in toks.indices(at) if toks.punct(index, text=";")),
        toks.size,
    )


def use_reader(toks: Toks, *, at: int) -> str | None:
    return next(
        (
            toks.text(index)
            for index in toks.indices(at, end=statement_end(toks, at=at))
            if toks.word(index) and toks.text(index) in READERS
        ),
        None,
    )


def path_attribute(toks: Toks, *, at: int) -> bool:
    open_at = attribute_at(toks, at)
    return open_at is not None and any(
        toks.text(index) == "path" and toks.punct(index + 1, text="=")
        for index in toks.indices(open_at, end=toks.after_group(open_at))
    )


def std_hits(toks: Toks, *, at: int) -> Iterator[Hit]:
    first, second, third, fourth = (toks.text(at + k) for k in range(4))
    if (first, second) == ("std", "as") and toks.word(at + 2):
        yield Hit(tag="std-alias", detail=f"std as {third}")
    if (first, second, third) == ("std", "::", "{") and std_group_renamed(
        toks, at=at
    ):
        yield Hit(tag="std-alias", detail="std::{self as ..}")
    if (first, second, third) == ("std", "::", "$") and toks.word(at + 3):
        yield Hit(tag="std-macro-ident", detail=f"std::${fourth}")
    if first in STD and second == "::" and third in INCLUDES:
        yield Hit(tag="macro-path", detail=f"{first}::{third}")


def renames_at(toks: Toks, *, at: int) -> Iterator[Hit]:
    yield from std_hits(toks, at=at)
    use = toks.word(at) and toks.text(at) == "use"
    reader = use_reader(toks, at=at) if use else None
    if reader is not None:
        yield Hit(tag="macro-path", detail=f"use .. {reader}")
    if path_attribute(toks, at=at):
        yield Hit(tag="path-attr", detail="#[path = ..]")


def renames(toks: Toks) -> Iterator[Hit]:
    for at in toks.indices():
        yield from renames_at(toks, at=at)


def include_call(toks: Toks, *, at: int) -> bool:
    return (
        toks.word(at)
        and toks.text(at) in INCLUDES
        and toks.punct(at + 1, text="!")
        and toks.is_kind(at + 2, kind=Kind.OPEN)
    )


def include_at(toks: Toks, *, at: int) -> Include:
    name = toks.text(at)
    closed = toks.is_kind(at + 4, kind=Kind.CLOSE)
    path = literal_path(toks.get(at + 3)) if closed else None
    if path is not None:
        return LiteralInclude(
            path=PurePosixPath(path), literal=path, text=name == "include_str"
        )
    return OtherInclude(call=f"{name}!(..)")


def includes(toks: Toks) -> Iterator[Include]:
    return (
        include_at(toks, at=at)
        for at in toks.indices()
        if include_call(toks, at=at)
    )


def vector_read(toks: Toks, *, at: int) -> str | None:
    call = (
        toks.punct(at + 1, text="::")
        and toks.text(at + 2) in VECTOR_LOADERS
        and toks.text(at + 3) == "("
        and toks.is_kind(at + 5, kind=Kind.CLOSE)
    )
    return literal_path(toks.get(at + 4)) if call else None


def spec_reader(toks: Toks, *, at: int) -> bool:
    return (
        toks.punct(at + 1, text="::")
        and toks.text(at + 2) == "spec"
        and toks.punct(at + 3, text="::")
        and toks.text(at + 4) in SPEC_READERS
        and toks.text(at + 5) == "("
    )


def reads_vector_file(toks: Toks, *, at: int) -> bool:
    local_fn = toks.text(at + 1) == "(" and not toks.punct(at - 1, text="::")
    helper = (
        toks.punct(at + 1, text="::")
        and toks.text(at + 2) in CASE_HELPERS
        and toks.text(at + 3) == "("
    )
    return (
        toks.word(at)
        and toks.text(at) == "vector_file"
        and not (
            toks.punct(at + 1, text="::") and toks.text(at + 2) in VECTOR_TYPES
        )
        and not local_fn
        and not helper
        and not spec_reader(toks, at=at)
    )


def vector_reads(toks: Toks) -> Iterator[str | None]:
    return (
        vector_read(toks, at=at)
        for at in toks.indices()
        if reads_vector_file(toks, at=at)
    )


@final
@record
class Span:
    start: int
    end: int
    region: Region

    def marks(self) -> Iterator[tuple[int, Region]]:
        return ((index, self.region) for index in range(self.start, self.end))


def constant_value(toks: Toks, *, start: int) -> tuple[int, int] | None:
    end = next(
        (
            index
            for index, depth in toks.levels(start, end=toks.size)
            if depth == 0 and toks.text(index) == ";"
        ),
        toks.size,
    )
    equals = next(
        (
            index
            for index, depth in toks.levels(start, end=end)
            if depth == 0 and toks.text(index) == "="
        ),
        None,
    )
    return (equals, end) if equals is not None else None


def ends_item(toks: Toks, *, previous: int) -> bool:
    return (
        previous < 0
        or toks.punct(previous, text=";")
        or toks.opens(previous, text="{")
        or toks.is_kind(previous, kind=Kind.CLOSE)
        or (toks.word(previous) and toks.text(previous) in ITEM_ENDS)
    )


def value_spans(
    toks: Toks,
    *,
    at: int,
    value: tuple[int, int],
) -> FrozenList[Span]:
    equals, stop = value
    logic = Parser(tokens=TokenRange(toks=toks, limit=stop)).behaviour(
        equals + 1
    )
    return FrozenList((
        Span(start=at, end=equals + 1, region=Region.TYPES),
        Span(
            start=equals + 1,
            end=stop,
            region=Region.LOGIC if logic else Region.DATA,
        ),
        Span(start=stop, end=stop + 1, region=Region.TYPES),
    ))


def value_item(toks: Toks, *, at: int) -> tuple[int, int] | None:
    plain = toks.text(at) in VALUE_ITEMS and toks.text(at + 1) not in NOT_VALUES
    return constant_value(toks, start=at) if plain else None


def item_spans(toks: Toks, *, at: int, previous: int) -> FrozenList[Span]:
    item = toks.word(at) and ends_item(toks, previous=previous)
    if item and toks.text(at) in TYPE_ITEMS:
        return FrozenList((
            Span(start=at, end=toks.after_item(at), region=Region.TYPES),
        ))
    value = value_item(toks, at=at) if item else None
    if value is not None:
        return value_spans(toks, at=at, value=value)
    return FrozenList((Span(start=at, end=at + 1, region=Region.LOGIC),))


def spans_at(toks: Toks, *, at: int, previous: int) -> FrozenList[Span]:
    open_at = attribute_at(toks, at)
    if cfg_test_at(toks, at):
        end = toks.after_item(at + CFG_TEST_LENGTH)
        return FrozenList((Span(start=at, end=end, region=Region.TEST),))
    if open_at is not None:
        return FrozenList((
            Span(start=at, end=toks.after_group(open_at), region=Region.ATTR),
        ))
    return item_spans(toks, at=at, previous=previous)


def _walk[T](
    toks: Toks,
    *,
    step: Callable[[int], Jump[T]],
    start: int = 0,
    end: int | None = None,
) -> Iterator[T]:
    def advance(jump: Jump[T], at: int) -> Jump[T]:
        return jump.skipped() if jump.held(at) else step(at)

    jumps = accumulate(
        toks.indices(start, end=end),
        advance,
        initial=Jump[T](resume=start),
    )
    return (found for jump in jumps for found in jump.found)


def region_jump(toks: Toks, at: int) -> Jump[Span]:
    spans = spans_at(toks, at=at, previous=at - 1)
    return Jump(found=spans, resume=max(span.end for span in spans))


def item_regions(toks: Toks) -> Iterator[Span]:
    return _walk(toks, step=partial(region_jump, toks))


def regions(toks: Toks) -> OrderedMapping[int, Region]:
    region = FrozenOrderedDict(
        (index, kind)
        for span in item_regions(toks)
        for index, kind in span.marks()
        if index < toks.size
    )
    data = FrozenList(lookups(toks, region=region))
    return FrozenOrderedDict((
        *region.items(),
        *(
            (index, Region.DATA)
            for start, end in data
            for index in range(start, min(end, toks.size))
        ),
    ))


@final
@record
class Going:
    at: int


@final
@record
class Done:
    at: int | None


type Loop = Going | Done


def _advanced(state: Loop, *, step: Callable[[int], Loop]) -> Loop:
    match state:
        case Going(at=at):
            return step(at)
        case Done():
            return state
        case _:
            assert_never(state)


def _repeated(
    start: int,
    *,
    step: Callable[[int], Loop],
    limit: int,
) -> int | None:
    def advance(state: Loop, _index: int) -> Loop:
        return _advanced(state, step=step)

    states = accumulate(
        range(limit - start + 2),
        advance,
        initial=Going(at=start),
    )
    return next((state.at for state in states if isinstance(state, Done)), None)


def _after(
    found: int | None,
    *,
    step: Callable[[int], int | None],
) -> int | None:
    return step(found) if found is not None else None


@final
@record
class TokenRange:
    toks: Toks
    limit: int

    def matches(self, at: int, *, kind: Kind, text: str = "") -> bool:
        return (
            at < self.limit
            and self.toks.is_kind(at, kind=kind)
            and (not text or self.toks.text(at) == text)
        )

    def take(self, at: int, *, kind: Kind, text: str = "") -> int | None:
        return at + 1 if self.matches(at, kind=kind, text=text) else None

    def close(self, at: int) -> int | None:
        return self.take(at, kind=Kind.CLOSE)

    def number(self, at: int) -> int | None:
        found = self.take(at, kind=Kind.NUM)
        return found if found is not None else self.take(at, kind=Kind.LIT)

    def literal(self, at: int) -> int | None:
        found = self.number(at)
        if found is not None:
            return found
        return _after(
            self.take(at, kind=Kind.PUNCT, text="-"), step=self.number
        )

    def range_dots(self, at: int) -> int | None:
        found = self.take(at, kind=Kind.PUNCT, text="..")
        return (
            found
            if found is not None
            else self.take(at, kind=Kind.PUNCT, text="..=")
        )


@final
@record
class Parser:
    tokens: TokenRange

    def behaviour(self, at: int) -> bool:
        return self.expr(at) != self.tokens.limit

    def expr(self, at: int) -> int | None:
        dots = _after(self._range_end(at), step=self.tokens.range_dots)
        if dots is not None:
            return self._range_end(dots)
        found = self.tokens.number(at)
        return found if found is not None else self._unary(at)

    def _unary(self, at: int) -> int | None:
        if self.tokens.matches(at, kind=Kind.PUNCT, text="-"):
            return self.tokens.number(at + 1)
        if self.tokens.matches(at, kind=Kind.PUNCT, text="&"):
            return self.expr(at + 1)
        if self.tokens.matches(at, kind=Kind.OPEN, text="("):
            return self._list(at + 1)
        if self.tokens.matches(at, kind=Kind.OPEN, text="["):
            return self._array(at + 1)
        return self._named(at)

    def _starts_path(self, at: int) -> bool:
        return self.tokens.matches(at, kind=Kind.WORD) or self.tokens.matches(
            at, kind=Kind.PUNCT, text="::"
        )

    def _named(self, at: int) -> int | None:
        if not self._starts_path(at):
            return None
        return _after(self._path(at), step=self._arguments)

    def _arguments(self, at: int) -> int | None:
        if self.tokens.matches(at, kind=Kind.OPEN, text="("):
            return self._list(at + 1)
        if self.tokens.matches(at, kind=Kind.OPEN, text="{"):
            return self._fields(at + 1)
        return at

    def name(self, at: int) -> int | None:
        found = (
            self.tokens.matches(at, kind=Kind.WORD)
            and self.tokens.toks.text(at) not in KEYWORDS
        )
        return at + 1 if found else None

    def _path(self, at: int) -> int | None:
        colons = self.tokens.take(at, kind=Kind.PUNCT, text="::")
        start = colons if colons is not None else at
        return _after(self.name(start), step=partial(path_rest, self))

    def _range_end(self, at: int) -> int | None:
        literal = self.tokens.literal(at)
        if literal is not None:
            return literal
        end = self._path(at) if self._starts_path(at) else None
        open_after = end is not None and (
            self.tokens.matches(end, kind=Kind.OPEN, text="(")
            or self.tokens.matches(end, kind=Kind.OPEN, text="{")
        )
        return None if open_after else end

    def _list(self, at: int) -> int | None:
        return _repeated(
            at,
            step=partial(_items_step, self, item=self.expr),
            limit=self.tokens.limit,
        )

    def _array(self, at: int) -> int | None:
        semicolon = _after(
            self.expr(at),
            step=partial(self.tokens.take, kind=Kind.PUNCT, text=";"),
        )
        if semicolon is not None:
            return _after(self.expr(semicolon), step=self.tokens.close)
        return self._list(at)

    def _fields(self, at: int) -> int | None:
        return _repeated(
            at,
            step=partial(fields_step, self),
            limit=self.tokens.limit,
        )

    def field(self, at: int) -> int | None:
        word = self.tokens.take(at, kind=Kind.WORD)
        named = (
            word if word is not None else self.tokens.take(at, kind=Kind.NUM)
        )
        colon = _after(
            named, step=partial(self.tokens.take, kind=Kind.PUNCT, text=":")
        )
        return self.expr(colon) if colon is not None else named

    def key(self, at: int) -> bool:
        literal = self.tokens.literal(at)
        if literal is not None:
            ranged = _after(
                self.tokens.range_dots(literal), step=self.tokens.literal
            )
            return self.tokens.limit in {literal, ranged}
        end = self._path(at)
        upper = end is not None and self.tokens.toks.text(end - 1)[:1].isupper()
        return (
            end is not None
            and upper
            and variant_fields(
                self.tokens.toks, open_at=end, end=self.tokens.limit
            )
        )


def path_rest(parser: Parser, at: int) -> int | None:
    colons = parser.tokens.take(at, kind=Kind.PUNCT, text="::")
    if colons is None:
        return at
    return _after(parser.name(colons), step=partial(path_rest, parser))


def _items_step(
    parser: Parser,
    at: int,
    *,
    item: Callable[[int], int | None],
) -> Loop:
    closed = parser.tokens.close(at)
    if closed is not None:
        return Done(at=closed)
    found = item(at)
    if found is None:
        return Done(at=None)
    comma = parser.tokens.take(found, kind=Kind.PUNCT, text=",")
    return (
        Going(at=comma)
        if comma is not None
        else Done(at=parser.tokens.close(found))
    )


def fields_step(parser: Parser, at: int) -> Loop:
    dots = parser.tokens.take(at, kind=Kind.PUNCT, text="..")
    if dots is not None:
        return Done(at=_after(parser.expr(dots), step=parser.tokens.close))
    return _items_step(parser, at=at, item=parser.field)


def variant_fields(toks: Toks, *, open_at: int, end: int) -> bool:
    fields = (
        toks.opens(open_at, text="(")
        and toks.after_group(open_at) == end
        and all(
            stop <= start or pattern(toks, start=start, end=stop)
            for start, stop in split_top(
                toks, start=open_at + 1, end=end - 1, separator=","
            )
        )
    )
    return open_at == end or fields


def split_top(
    toks: Toks,
    *,
    start: int,
    end: int,
    separator: str,
) -> Iterator[tuple[int, int]]:
    cuts = (
        index
        for index, depth in toks.levels(start, end=end)
        if depth == 0 and toks.punct(index, text=separator)
    )
    return (
        (before + 1, cut)
        for before, cut in pairwise(chain((start - 1,), cuts, (end,)))
    )


def pattern(toks: Toks, *, start: int, end: int) -> bool:
    wildcard = end == start + 1 and toks.text(start) == "_"
    return wildcard or all(
        Parser(tokens=TokenRange(toks=toks, limit=stop)).key(part)
        for part, stop in split_top(toks, start=start, end=end, separator="|")
    )


def top_text(toks: Toks, *, index: int, depth: int, text: str) -> bool:
    return (
        depth == 0
        and toks.text(index) == text
        and not toks.is_kind(index, kind=Kind.LIT)
    )


def top_find(toks: Toks, *, start: int, end: int, text: str) -> int | None:
    return next(
        (
            index
            for index, depth in toks.levels(start, end=end)
            if top_text(toks, index=index, depth=depth, text=text)
        ),
        None,
    )


def local_name(toks: Toks, *, index: int, start: int, end: int) -> bool:
    text = toks.text(index)
    return (
        toks.word(index)
        and text[:1] in LOCAL_STARTS
        and text not in BOOLEANS
        and not (index > start and toks.text(index - 1) == "::")
        and not (index + 1 < end and toks.text(index + 1) in LOCAL_FOLLOWERS)
    )


def names_local(toks: Toks, *, start: int, end: int) -> bool:
    return any(
        local_name(toks, index=index, start=start, end=end)
        for index in range(start, end)
    )


def row(toks: Toks, *, start: int, end: int) -> tuple[int, int] | None:
    arrow = top_find(toks, start=start, end=end, text="=>")
    if arrow is None:
        return None
    value = arrow + 1
    data = (
        end > value
        and not Parser(tokens=TokenRange(toks=toks, limit=end)).behaviour(value)
        and not names_local(toks, start=value, end=end)
    )
    return (
        (value, end) if data and pattern(toks, start=start, end=arrow) else None
    )


def rows(
    toks: Toks,
    *,
    start: int,
    end: int,
) -> FrozenList[tuple[int, int]] | None:
    found = FrozenList(
        row(toks, start=part, end=stop)
        for part, stop in split_top(toks, start=start, end=end, separator=",")
        if stop > part
    )
    kept = FrozenList(value for value in found if value is not None)
    return kept if len(kept) == len(found) else None


def match_rows(toks: Toks, *, at: int) -> FrozenList[tuple[int, int]] | None:
    open_at = top_find(toks, start=at + 1, end=toks.size, text="{")
    if open_at is None or not toks.is_kind(open_at, kind=Kind.OPEN):
        return None
    found = rows(toks, start=open_at + 1, end=toks.after_group(open_at) - 1)
    return found if len(found or ()) >= MIN_LOOKUP_ROWS else None


def lookup(toks: Toks, *, at: int) -> FrozenList[tuple[int, int]] | None:
    enum_map = (
        toks.text(at) == "enum_map"
        and toks.text(at + 1) == "!"
        and toks.is_kind(at + 2, kind=Kind.OPEN)
    )
    if toks.text(at) == "match":
        return match_rows(toks, at=at)
    if enum_map:
        return rows(toks, start=at + 3, end=toks.after_group(at + 2) - 1)
    return None


def lookups(
    toks: Toks,
    *,
    region: OrderedMapping[int, Region],
) -> Iterator[tuple[int, int]]:
    for at in toks.indices():
        if region.get(at) == Region.LOGIC and toks.word(at):
            yield from lookup(toks, at=at) or ()


def lint_name(toks: Toks, *, at: int) -> tuple[str, int]:
    name = toks.text(at)
    if toks.text(at + 1) == "::" and toks.word(at + 2):
        return f"{name}::{toks.text(at + 2)}", at + 2
    return name, at


def lint_name_jump(toks: Toks, at: int) -> Jump[str]:
    if toks.text(at) == "reason" and toks.text(at + 1) == "=":
        return Jump(resume=at + 3)
    if not toks.word(at):
        return Jump(resume=at + 1)
    name, last = lint_name(toks, at=at)
    return Jump(found=FrozenList((name,)), resume=last + 1)


def lint_names(toks: Toks, *, start: int, end: int) -> Iterator[str]:
    return _walk(toks, step=partial(lint_name_jump, toks), start=start, end=end)


def lint_level(toks: Toks, *, at: int) -> bool:
    return (
        toks.word(at)
        and toks.text(at) in LINT_LEVELS
        and toks.text(at + 1) == "("
    )


def const_conversion(toks: Toks, *, stop: int) -> bool:
    return (
        toks.text(stop) == "]"
        and toks.text(stop + 1) == "pub"
        and toks.text(stop + 2) == "const"
        and toks.text(stop + 3) == "fn"
    )


def denied_lints(
    toks: Toks,
    *,
    at: int,
    stop: int,
    denied: OrderedSet[str],
) -> Iterator[Hit]:
    level = toks.text(at)
    return (
        Hit(
            tag="lint-attr",
            detail=f"line {toks.line(at)}: {level}({lint}) {SUPPRESSES}",
        )
        for lint in lint_names(toks, start=at + 2, end=stop - 1)
        if lint in denied
        and not (
            level == "expect"
            and lint == "clippy::as_conversions"
            and const_conversion(toks, stop=stop)
        )
    )


def lint_attr_jump(
    toks: Toks,
    at: int,
    *,
    denied: OrderedSet[str],
) -> Jump[Hit]:
    if not lint_level(toks, at=at):
        return Jump(resume=at + 1)
    stop = toks.after_group(at + 1)
    return Jump(
        found=FrozenList(denied_lints(toks, at=at, stop=stop, denied=denied)),
        resume=stop,
    )


def lint_attr(
    toks: Toks,
    *,
    start: int,
    end: int,
    denied: OrderedSet[str],
) -> Iterator[Hit]:
    return _walk(
        toks,
        step=partial(lint_attr_jump, toks, denied=denied),
        start=start,
        end=end,
    )


def use_end_jump(toks: Toks, at: int) -> Jump[int]:
    if toks.is_kind(at, kind=Kind.OPEN):
        return Jump(resume=toks.after_group(at))
    return Jump(
        found=FrozenList((at,) if toks.punct(at, text=";") else ()),
        resume=at + 1,
    )


def use_end(toks: Toks, *, at: int) -> int:
    step = partial(use_end_jump, toks)
    return next(
        _walk(toks, step=step, start=at),
        max(at, toks.size),
    )


def group_name(toks: Toks, *, index: int, depth: int) -> bool:
    return (
        depth == 0
        and toks.word(index)
        and toks.text(index) not in UNIMPORTED
        and toks.text(index - 1) != "as"
    )


def group_names(toks: Toks, *, open_at: int) -> str:
    names = FrozenList(
        toks.text(index)
        for index, depth in toks.levels(
            open_at + 1, end=toks.after_group(open_at) - 1
        )
        if group_name(toks, index=index, depth=depth)
    )
    return f"{{{', '.join(names)}}}" if names else ""


def imported_names(toks: Toks, *, at: int) -> str:
    if toks.text(at) == "*":
        return "*"
    if toks.word(at):
        return toks.text(at)
    return group_names(toks, open_at=at) if toks.opens(at, text="{") else ""


def enum_path(toks: Toks, *, index: int) -> bool:
    name = toks.text(index)
    return (
        toks.word(index)
        and name[:1].isupper()
        and name != "Self"
        and toks.text(index + 1) == "::"
    )


def variant_imports(toks: Toks, *, at: int) -> Iterator[Hit]:
    for index in toks.indices(at + 1, end=use_end(toks, at=at)):
        names = (
            imported_names(toks, at=index + 2)
            if enum_path(toks, index=index)
            else ""
        )
        if names:
            yield Hit(
                tag="variant-import",
                detail=f"line {toks.line(index)}: {toks.text(index)}::{names} {THROUGH_ENUM}",
            )


def stripped(text: str, *, suffixes: OrderedSequence[str]) -> str:
    suffix = next((end for end in suffixes if text.endswith(end)), "")
    return text.removesuffix(suffix) if suffix else text


def small(digits: str) -> bool:
    return digits.lstrip("0") in SMALL


def ascii_digit(char: str) -> bool:
    return char.isascii() and char.isdigit()


def zero_or_one(text: str) -> bool:
    plain = text.replace("_", "")
    if plain.startswith(RADIX_PREFIXES):
        digits = stripped(plain[2:], suffixes=SUFFIXES)
        return bool(digits) and small(digits)
    value = stripped(plain, suffixes=FrozenList((*SUFFIXES, *FLOATS)))
    whole, _, fraction = value.partition(".")
    return (
        any(ascii_digit(c) for c in value)
        and small(whole)
        and all(ascii_digit(c) for c in whole)
        and all(c == "0" for c in fraction)
    )


def magic(toks: Toks, *, at: int, region: Region | None) -> bool:
    return (
        region == Region.LOGIC
        and toks.is_kind(at, kind=Kind.NUM)
        and not zero_or_one(toks.text(at))
        and not (toks.text(at - 1) == ";" and toks.text(at + 1) == "]")
    )


def code_hits(toks: Toks, *, at: int, region: Region | None) -> Iterator[Hit]:
    if toks.word(at) and toks.text(at) == "use" and toks.text(at + 1) != "<":
        yield from variant_imports(toks, at=at)
    if magic(toks, at=at, region=region):
        yield Hit(
            tag="magic-literal", detail=f"line {toks.line(at)}: {toks.text(at)}"
        )


def lint_step(
    toks: Toks,
    at: int,
    *,
    region: OrderedMapping[int, Region],
    test_file: bool,
    denied: OrderedSet[str],
) -> Jump[Hit]:
    here = region.get(at)
    in_test = test_file or here == Region.TEST
    open_at = attribute_at(toks, at)
    if open_at is not None:
        end = toks.after_group(open_at)
        hits = (
            lint_attr(toks, start=at, end=end, denied=denied)
            if not in_test
            else ()
        )
        return Jump(found=FrozenList(hits), resume=end)
    return Jump(
        found=FrozenList(
            code_hits(toks, at=at, region=here) if not in_test else ()
        ),
        resume=at + 1,
    )


def lints(
    toks: Toks,
    *,
    region: OrderedMapping[int, Region],
    test_file: bool,
    denied: OrderedSet[str],
) -> Iterator[Hit]:
    return _walk(
        toks,
        step=partial(
            lint_step, toks, region=region, test_file=test_file, denied=denied
        ),
    )
