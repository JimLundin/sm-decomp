from dataclasses import dataclass
from enum import Enum, auto
lazy from collections.abc import Container, Iterator, Mapping

from std.collections import FrozenList, FrozenOrderedSet

from sm_tools.cleanroom.core.tokens import Toks, literal_path
from sm_tools.repository.core.rust import Kind


class Region(Enum):
    LOGIC = auto()
    DATA = auto()
    TYPES = auto()
    ATTR = auto()
    TEST = auto()


@dataclass(frozen=True, slots=True)
class Hit:
    tag: str
    detail: str


@dataclass(frozen=True, slots=True)
class LiteralInclude:
    path: str
    text: bool


@dataclass(frozen=True, slots=True)
class OtherInclude:
    call: str


type Include = LiteralInclude | OtherInclude


@dataclass(frozen=True, slots=True)
class Source:
    hits: FrozenList[Hit]
    includes: FrozenList[Include]
    vector_reads: FrozenList[str | None]


INCLUDES = FrozenOrderedSet(("include", "include_str"))
READERS = FrozenOrderedSet(("include", "include_str", "include_bytes"))
SPEC_READERS = FrozenOrderedSet(("entries", "check", "cited"))
LINT_LEVELS = FrozenOrderedSet(("allow", "expect", "warn"))
ITEM_ENDS = FrozenOrderedSet(("pub", "mut"))
TYPE_ITEMS = FrozenOrderedSet(("struct", "enum", "union", "type"))
VALUE_ITEMS = FrozenOrderedSet(("const", "static"))
NOT_VALUES = FrozenOrderedSet(("fn", "unsafe", "extern"))
LOCAL_FOLLOWERS = FrozenOrderedSet(("(", "::", ":"))
GROUP_STARTS = FrozenOrderedSet(("{", ","))
UNIMPORTED = FrozenOrderedSet(("self", "as"))
BOOLEANS = FrozenOrderedSet(("true", "false"))
STD = FrozenOrderedSet(("std", "core", "alloc"))
KEYWORDS = FrozenOrderedSet((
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
SUFFIXES = FrozenList((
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
FLOATS = FrozenList(("f32", "f64"))
RADIX_PREFIXES = ("0x", "0o", "0b")
LOCAL_STARTS = FrozenOrderedSet("abcdefghijklmnopqrstuvwxyz_")
SMALL = FrozenOrderedSet(("", "1"))
CFG_TEST_LENGTH = 7
SUPPRESSES = "suppresses a lint the workspace denies"
THROUGH_ENUM = "(name a variant through its enum)"
MIN_LOOKUP_ROWS = 2


def check(toks: Toks, *, test_file: bool, denied: Container[str]) -> Source:
    return Source(
        FrozenList((
            *renames(toks),
            *lints(toks, regions(toks), test_file=test_file, denied=denied),
        )),
        FrozenList(includes(toks)),
        FrozenList(vector_reads(toks)),
    )


def std_group_renamed(toks: Toks, at: int) -> bool:
    return any(
        toks.text(index - 1) in GROUP_STARTS
        and toks.text(index) == "self"
        and toks.text(index + 1) == "as"
        for index in toks.indices(at + 3, toks.after_group(at + 2))
    )


def statement_end(toks: Toks, at: int) -> int:
    return next(
        (index for index in toks.indices(at) if toks.punct(index, ";")),
        toks.size,
    )


def use_reader(toks: Toks, at: int) -> str | None:
    return next(
        (
            toks.text(index)
            for index in toks.indices(at, statement_end(toks, at))
            if toks.word(index) and toks.text(index) in READERS
        ),
        None,
    )


def path_attribute(toks: Toks, at: int) -> bool:
    open_at = toks.attribute_at(at)
    return open_at is not None and any(
        toks.text(index) == "path" and toks.punct(index + 1, "=")
        for index in toks.indices(open_at, toks.after_group(open_at))
    )


def std_hits(toks: Toks, at: int) -> Iterator[Hit]:
    first, second, third, fourth = (toks.text(at + k) for k in range(4))
    if (first, second) == ("std", "as") and toks.word(at + 2):
        yield Hit("std-alias", f"std as {third}")
    if (first, second, third) == ("std", "::", "{") and std_group_renamed(
        toks, at
    ):
        yield Hit("std-alias", "std::{self as ..}")
    if (first, second, third) == ("std", "::", "$") and toks.word(at + 3):
        yield Hit("std-macro-ident", f"std::${fourth}")
    if first in STD and second == "::" and third in INCLUDES:
        yield Hit("macro-path", f"{first}::{third}")


def renames_at(toks: Toks, at: int) -> Iterator[Hit]:
    yield from std_hits(toks, at)
    use = toks.word(at) and toks.text(at) == "use"
    reader = use_reader(toks, at) if use else None
    if reader is not None:
        yield Hit("macro-path", f"use .. {reader}")
    if path_attribute(toks, at):
        yield Hit("path-attr", "#[path = ..]")


def renames(toks: Toks) -> Iterator[Hit]:
    for at in toks.indices():
        yield from renames_at(toks, at)


def include_call(toks: Toks, at: int) -> bool:
    return (
        toks.word(at)
        and toks.text(at) in INCLUDES
        and toks.punct(at + 1, "!")
        and toks.is_kind(at + 2, Kind.OPEN)
    )


def include_at(toks: Toks, at: int) -> Include:
    name = toks.text(at)
    closed = toks.is_kind(at + 4, Kind.CLOSE)
    path = literal_path(toks.get(at + 3)) if closed else None
    if path is not None:
        return LiteralInclude(path, text=name == "include_str")
    return OtherInclude(f"{name}!(..)")


def includes(toks: Toks) -> Iterator[Include]:
    return (
        include_at(toks, at) for at in toks.indices() if include_call(toks, at)
    )


def vector_read(toks: Toks, at: int) -> str | None:
    call = (
        toks.punct(at + 1, "::")
        and toks.text(at + 2) == "read"
        and toks.text(at + 3) == "("
        and toks.is_kind(at + 5, Kind.CLOSE)
    )
    return literal_path(toks.get(at + 4)) if call else None


def spec_reader(toks: Toks, at: int) -> bool:
    return (
        toks.punct(at + 1, "::")
        and toks.text(at + 2) == "spec"
        and toks.punct(at + 3, "::")
        and toks.text(at + 4) in SPEC_READERS
        and toks.text(at + 5) == "("
    )


def reads_vector_file(toks: Toks, at: int) -> bool:
    local_fn = toks.text(at + 1) == "(" and not toks.punct(at - 1, "::")
    return (
        toks.word(at)
        and toks.text(at) == "vector_file"
        and not local_fn
        and not spec_reader(toks, at)
    )


def vector_reads(toks: Toks) -> Iterator[str | None]:
    return (
        vector_read(toks, at)
        for at in toks.indices()
        if reads_vector_file(toks, at)
    )


@dataclass(frozen=True, slots=True)
class Span:
    start: int
    end: int
    region: Region

    def marks(self) -> Iterator[tuple[int, Region]]:
        return ((index, self.region) for index in range(self.start, self.end))


def constant_value(toks: Toks, start: int) -> tuple[int, int] | None:
    end = next(
        (
            index
            for index, depth in toks.levels(start, toks.size)
            if depth == 0 and toks.text(index) == ";"
        ),
        toks.size,
    )
    equals = next(
        (
            index
            for index, depth in toks.levels(start, end)
            if depth == 0 and toks.text(index) == "="
        ),
        None,
    )
    return (equals, end) if equals is not None else None


def ends_item(toks: Toks, previous: int) -> bool:
    return (
        previous < 0
        or toks.punct(previous, ";")
        or toks.opens(previous, "{")
        or toks.is_kind(previous, Kind.CLOSE)
        or (toks.word(previous) and toks.text(previous) in ITEM_ENDS)
    )


def value_spans(
    toks: Toks, at: int, value: tuple[int, int]
) -> FrozenList[Span]:
    equals, stop = value
    logic = Data(toks, equals + 1, stop).behaviour()
    return FrozenList((
        Span(at, equals + 1, Region.TYPES),
        Span(equals + 1, stop, Region.LOGIC if logic else Region.DATA),
        Span(stop, stop + 1, Region.TYPES),
    ))


def value_item(toks: Toks, at: int) -> tuple[int, int] | None:
    plain = toks.text(at) in VALUE_ITEMS and toks.text(at + 1) not in NOT_VALUES
    return constant_value(toks, at) if plain else None


def item_spans(toks: Toks, at: int, previous: int) -> FrozenList[Span]:
    item = toks.word(at) and ends_item(toks, previous)
    if item and toks.text(at) in TYPE_ITEMS:
        return FrozenList((Span(at, toks.after_item(at), Region.TYPES),))
    value = value_item(toks, at) if item else None
    if value is not None:
        return value_spans(toks, at, value)
    return FrozenList((Span(at, at + 1, Region.LOGIC),))


def spans_at(toks: Toks, at: int, previous: int) -> FrozenList[Span]:
    open_at = toks.attribute_at(at)
    if toks.cfg_test_at(at):
        end = toks.after_item(at + CFG_TEST_LENGTH)
        return FrozenList((Span(at, end, Region.TEST),))
    if open_at is not None:
        return FrozenList((Span(at, toks.after_group(open_at), Region.ATTR),))
    return item_spans(toks, at, previous)


def item_regions(toks: Toks) -> Iterator[Span]:
    at = 0
    while at < toks.size:
        spans = spans_at(toks, at, at - 1)
        yield from spans
        at = max(span.end for span in spans)


def regions(toks: Toks) -> Mapping[int, Region]:
    region = {
        index: kind
        for span in item_regions(toks)
        for index, kind in span.marks()
        if index < toks.size
    }
    data = FrozenList(lookups(toks, region))
    return region | {
        index: Region.DATA
        for start, end in data
        for index in range(start, min(end, toks.size))
    }


class Data:
    __slots__: tuple[str, ...] = ("at", "limit", "toks")

    def __init__(self, toks: Toks, at: int, limit: int) -> None:
        self.toks: Toks = toks
        self.at: int = at
        self.limit: int = limit

    def behaviour(self) -> bool:
        return not (self.expr() and self.at == self.limit)

    def tok(self, kind: Kind, text: str = "") -> bool:
        return (
            self.at < self.limit
            and self.toks.is_kind(self.at, kind)
            and (not text or self.toks.text(self.at) == text)
        )

    def take(self, kind: Kind, text: str = "") -> bool:
        found = self.tok(kind, text)
        self.at += int(found)
        return found

    def rewind(self, start: int) -> bool:
        self.at = start
        return False

    def number(self) -> bool:
        return self.take(Kind.NUM) or self.take(Kind.LIT)

    def literal(self) -> bool:
        start = self.at
        return (
            self.number()
            or (self.take(Kind.PUNCT, "-") and self.number())
            or self.rewind(start)
        )

    def range_dots(self) -> bool:
        return self.take(Kind.PUNCT, "..") or self.take(Kind.PUNCT, "..=")

    def expr(self) -> bool:
        start = self.at
        if self.range_end() and self.range_dots():
            return self.range_end()
        self.at = start
        return self.number() or self.unary()

    def unary(self) -> bool:
        if self.take(Kind.PUNCT, "-"):
            return self.number()
        if self.take(Kind.PUNCT, "&"):
            return self.expr()
        if self.take(Kind.OPEN, "("):
            return self.list()
        if self.take(Kind.OPEN, "["):
            return self.array()
        return self.named()

    def named(self) -> bool:
        start = self.tok(Kind.WORD) or self.tok(Kind.PUNCT, "::")
        return start and self.path() and self.arguments()

    def arguments(self) -> bool:
        if self.take(Kind.OPEN, "("):
            return self.list()
        return not self.take(Kind.OPEN, "{") or self.fields()

    def name(self) -> bool:
        found = self.tok(Kind.WORD) and self.toks.text(self.at) not in KEYWORDS
        self.at += int(found)
        return found

    def path(self) -> bool:
        _ = self.take(Kind.PUNCT, "::")
        named = self.name()
        while named and self.take(Kind.PUNCT, "::"):
            named = self.name()
        return named

    def range_end(self) -> bool:
        return self.literal() or (
            (self.tok(Kind.WORD) or self.tok(Kind.PUNCT, "::"))
            and self.path()
            and not self.tok(Kind.OPEN, "(")
            and not self.tok(Kind.OPEN, "{")
        )

    def list(self) -> bool:
        while not self.take(Kind.CLOSE):
            item = self.expr()
            if not (item and self.take(Kind.PUNCT, ",")):
                return item and self.take(Kind.CLOSE)
        return True

    def array(self) -> bool:
        start = self.at
        if self.expr() and self.take(Kind.PUNCT, ";"):
            return self.expr() and self.take(Kind.CLOSE)
        return self.rewind(start) or self.list()

    def fields(self) -> bool:
        while not self.take(Kind.CLOSE):
            if self.take(Kind.PUNCT, ".."):
                return self.expr() and self.take(Kind.CLOSE)
            item = self.field()
            if not (item and self.take(Kind.PUNCT, ",")):
                return item and self.take(Kind.CLOSE)
        return True

    def field(self) -> bool:
        named = self.take(Kind.WORD) or self.take(Kind.NUM)
        return named and (not self.take(Kind.PUNCT, ":") or self.expr())

    def key(self) -> bool:
        start = self.at
        end = self.limit
        if self.literal():
            return self.at == end or (
                self.range_dots() and self.literal() and self.at == end
            )
        self.at = start
        upper = self.path() and self.toks.text(self.at - 1)[:1].isupper()
        return upper and variant_fields(self.toks, self.at, end)


def variant_fields(toks: Toks, open_at: int, end: int) -> bool:
    fields = (
        toks.opens(open_at, "(")
        and toks.after_group(open_at) == end
        and all(
            stop <= start or pattern(toks, start, stop)
            for start, stop in split_top(toks, open_at + 1, end - 1, ",")
        )
    )
    return open_at == end or fields


def split_top(
    toks: Toks, start: int, end: int, separator: str
) -> FrozenList[tuple[int, int]]:
    cuts = FrozenList((
        *(
            index
            for index, depth in toks.levels(start, end)
            if depth == 0 and toks.punct(index, separator)
        ),
        end,
    ))
    starts = (start, *(cut + 1 for cut in cuts))
    return FrozenList(zip(starts, cuts, strict=False))


def pattern(toks: Toks, start: int, end: int) -> bool:
    wildcard = end == start + 1 and toks.text(start) == "_"
    return wildcard or all(
        Data(toks, part, stop).key()
        for part, stop in split_top(toks, start, end, "|")
    )


def top_find(toks: Toks, start: int, end: int, text: str) -> int | None:
    return next(
        (
            index
            for index, depth in toks.levels(start, end)
            if depth == 0
            and toks.text(index) == text
            and not toks.is_kind(index, Kind.LIT)
        ),
        None,
    )


def local_name(toks: Toks, index: int, start: int, end: int) -> bool:
    text = toks.text(index)
    return (
        toks.word(index)
        and text[:1] in LOCAL_STARTS
        and text not in BOOLEANS
        and not (index > start and toks.text(index - 1) == "::")
        and not (index + 1 < end and toks.text(index + 1) in LOCAL_FOLLOWERS)
    )


def names_local(toks: Toks, start: int, end: int) -> bool:
    return any(
        local_name(toks, index, start, end) for index in range(start, end)
    )


def row(toks: Toks, start: int, end: int) -> tuple[int, int] | None:
    arrow = top_find(toks, start, end, "=>")
    if arrow is None:
        return None
    value = arrow + 1
    data = (
        end > value
        and not Data(toks, value, end).behaviour()
        and not names_local(toks, value, end)
    )
    return (value, end) if data and pattern(toks, start, arrow) else None


def rows(
    toks: Toks, start: int, end: int
) -> FrozenList[tuple[int, int]] | None:
    found = FrozenList(
        row(toks, part, stop)
        for part, stop in split_top(toks, start, end, ",")
        if stop > part
    )
    kept = FrozenList(value for value in found if value is not None)
    return kept if len(kept) == len(found) else None


def match_rows(toks: Toks, at: int) -> FrozenList[tuple[int, int]] | None:
    open_at = top_find(toks, at + 1, toks.size, "{")
    if open_at is None or not toks.is_kind(open_at, Kind.OPEN):
        return None
    found = rows(toks, open_at + 1, toks.after_group(open_at) - 1)
    return found if len(found or ()) >= MIN_LOOKUP_ROWS else None


def lookup(toks: Toks, at: int) -> FrozenList[tuple[int, int]] | None:
    enum_map = (
        toks.text(at) == "enum_map"
        and toks.text(at + 1) == "!"
        and toks.is_kind(at + 2, Kind.OPEN)
    )
    if toks.text(at) == "match":
        return match_rows(toks, at)
    if enum_map:
        return rows(toks, at + 3, toks.after_group(at + 2) - 1)
    return None


def lookups(
    toks: Toks, region: Mapping[int, Region]
) -> Iterator[tuple[int, int]]:
    for at in toks.indices():
        if region.get(at) == Region.LOGIC and toks.word(at):
            yield from lookup(toks, at) or ()


def lint_name(toks: Toks, at: int) -> tuple[str, int]:
    name = toks.text(at)
    if toks.text(at + 1) == "::" and toks.word(at + 2):
        return f"{name}::{toks.text(at + 2)}", at + 2
    return name, at


def lint_names(toks: Toks, start: int, end: int) -> Iterator[str]:
    at = start
    while at < end:
        if toks.text(at) == "reason" and toks.text(at + 1) == "=":
            at += 3
            continue
        if toks.word(at):
            name, at = lint_name(toks, at)
            yield name
        at += 1


def lint_level(toks: Toks, at: int) -> bool:
    return (
        toks.word(at)
        and toks.text(at) in LINT_LEVELS
        and toks.text(at + 1) == "("
    )


def denied_lints(
    toks: Toks, at: int, stop: int, denied: Container[str]
) -> Iterator[Hit]:
    level = toks.text(at)
    return (
        Hit("lint-attr", f"line {toks.line(at)}: {level}({lint}) {SUPPRESSES}")
        for lint in lint_names(toks, at + 2, stop - 1)
        if lint in denied
    )


def lint_attr(
    toks: Toks, start: int, end: int, denied: Container[str]
) -> Iterator[Hit]:
    at = start
    while at < end:
        if not lint_level(toks, at):
            at += 1
            continue
        stop = toks.after_group(at + 1)
        yield from denied_lints(toks, at, stop, denied)
        at = stop


def use_end(toks: Toks, at: int) -> int:
    end = at
    while end < toks.size and not toks.punct(end, ";"):
        end = toks.after_group(end) if toks.is_kind(end, Kind.OPEN) else end + 1
    return end


def group_names(toks: Toks, open_at: int) -> str:
    names = FrozenList(
        toks.text(index)
        for index, depth in toks.levels(
            open_at + 1, toks.after_group(open_at) - 1
        )
        if depth == 0
        and toks.word(index)
        and toks.text(index) not in UNIMPORTED
        and toks.text(index - 1) != "as"
    )
    return f"{{{', '.join(names)}}}" if names else ""


def imported_names(toks: Toks, at: int) -> str:
    if toks.text(at) == "*":
        return "*"
    if toks.word(at):
        return toks.text(at)
    return group_names(toks, at) if toks.opens(at, "{") else ""


def enum_path(toks: Toks, index: int) -> bool:
    name = toks.text(index)
    return (
        toks.word(index)
        and name[:1].isupper()
        and name != "Self"
        and toks.text(index + 1) == "::"
    )


def variant_imports(toks: Toks, at: int) -> Iterator[Hit]:
    for index in toks.indices(at + 1, use_end(toks, at)):
        names = (
            imported_names(toks, index + 2) if enum_path(toks, index) else ""
        )
        if names:
            yield Hit(
                "variant-import",
                f"line {toks.line(index)}: {toks.text(index)}::{names} {THROUGH_ENUM}",
            )


def stripped(text: str, suffixes: FrozenList[str]) -> str:
    suffix = next((end for end in suffixes if text.endswith(end)), "")
    return text.removesuffix(suffix) if suffix else text


def small(digits: str) -> bool:
    return digits.lstrip("0") in SMALL


def ascii_digit(char: str) -> bool:
    return char.isascii() and char.isdigit()


def zero_or_one(text: str) -> bool:
    plain = text.replace("_", "")
    if plain.startswith(RADIX_PREFIXES):
        digits = stripped(plain[2:], SUFFIXES)
        return bool(digits) and small(digits)
    value = stripped(plain, FrozenList((*SUFFIXES, *FLOATS)))
    whole, _, fraction = value.partition(".")
    return (
        any(ascii_digit(c) for c in value)
        and small(whole)
        and all(ascii_digit(c) for c in whole)
        and all(c == "0" for c in fraction)
    )


def magic(toks: Toks, at: int, region: Region | None) -> bool:
    return (
        region == Region.LOGIC
        and toks.is_kind(at, Kind.NUM)
        and not zero_or_one(toks.text(at))
        and not (toks.text(at - 1) == ";" and toks.text(at + 1) == "]")
    )


def code_hits(toks: Toks, at: int, region: Region | None) -> Iterator[Hit]:
    if toks.word(at) and toks.text(at) == "use" and toks.text(at + 1) != "<":
        yield from variant_imports(toks, at)
    if magic(toks, at, region):
        yield Hit("magic-literal", f"line {toks.line(at)}: {toks.text(at)}")


@dataclass(frozen=True, slots=True)
class Step:
    hits: FrozenList[Hit]
    end: int


def lint_step(
    toks: Toks,
    at: int,
    region: Mapping[int, Region],
    *,
    test_file: bool,
    denied: Container[str],
) -> Step:
    here = region.get(at)
    in_test = test_file or here == Region.TEST
    open_at = toks.attribute_at(at)
    if open_at is not None:
        end = toks.after_group(open_at)
        hits = lint_attr(toks, at, end, denied) if not in_test else ()
        return Step(FrozenList(hits), end)
    return Step(
        FrozenList(code_hits(toks, at, here) if not in_test else ()), at + 1
    )


def lints(
    toks: Toks,
    region: Mapping[int, Region],
    *,
    test_file: bool,
    denied: Container[str],
) -> Iterator[Hit]:
    at = 0
    while at < toks.size:
        step = lint_step(toks, at, region, test_file=test_file, denied=denied)
        yield from step.hits
        at = step.end
