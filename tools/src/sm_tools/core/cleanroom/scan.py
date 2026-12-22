import re
from enum import Enum, auto
from functools import reduce
from itertools import accumulate, islice, pairwise, takewhile
from pathlib import PurePosixPath
from typing import Final, final
lazy from collections.abc import Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSequence,
)
from std.record import record
from std.result import Ok, catching

from sm_tools.core.cleanroom.lexicon import (
    FNV_OFFSET,
    Lexicon,
    hash_step,
    lines,
)
from sm_tools.core.cleanroom.tokens import Jump

HEX_DIGIT: Final = re.compile(r"[0-9A-Fa-f]")
MARKERS: Final = FrozenList((
    "romaddress::new(",
    "source::bank(",
    "lorom::",
    "lorom(",
))
BANKS: Final = FrozenOrderedSet(("bank", "banks"))
BANK_DIGITS: Final = 2
OFFSET_DIGITS: Final = 4
BANK_FORM_LENGTH: Final = 5
WORD_JOINERS: Final = FrozenOrderedSet("_.")
CONTINUATION_FIRST: Final = b"\x80"
CONTINUATION_END: Final = b"\xc0"


SOURCE_SUFFIXES: Final = FrozenOrderedSet((".rs", ".md", ".toml"))


class Class(Enum):
    ADDRESS_FORM = auto()
    ADDRESS_KNOWN = auto()
    ROUTE = auto()

    @property
    def label(self) -> str:
        return self.name.lower().replace("_", "-")


@final
@record
class Finding:
    path: PurePosixPath
    line: int
    kind: Class
    detail: str

    def text(self) -> str:
        return f"{self.path}:{self.line}: {self.kind.label}: {self.detail}"

    def key(self) -> tuple[Class, str]:
        return self.kind, self.detail


@final
@record
class Hit:
    kind: Class
    detail: str


def is_hex(char: str) -> bool:
    return HEX_DIGIT.fullmatch(char) is not None


def hex_run(chars: str, *, start: int) -> int:
    return sum(1 for _ in takewhile(is_hex, chars[start:]))


def char_at(chars: str, *, index: int) -> str:
    return chars[index : index + 1] if index >= 0 else ""


def joins_word(char: str) -> bool:
    return char.isalnum() or char in WORD_JOINERS


def marker_hits(lower: str) -> Iterator[Hit]:
    return (
        Hit(kind=Class.ADDRESS_FORM, detail=marker.rstrip("(:"))
        for marker in MARKERS
        if marker in lower
    )


def separators(lower: str) -> Iterator[int]:
    yield -1
    yield from (
        index
        for index, char in enumerate(lower)
        if not (char.isalnum() or char == "$")
    )
    yield len(lower)


def words(lower: str) -> Iterator[str]:
    return (
        lower[start + 1 : end] for start, end in pairwise(separators(lower))
    )


def bank_hits(lower: str) -> Iterator[Hit]:
    for first, second in pairwise(words(lower)):
        digits = second.lstrip("$")
        bank = len(digits) == BANK_DIGITS and all(is_hex(c) for c in digits)
        if first in BANKS and bank:
            yield Hit(kind=Class.ADDRESS_FORM, detail=f"bank {second}")


def known(lex: Lexicon, *, token: str) -> bool:
    up = token.upper()
    wram = up.removeprefix("7E")
    match len(up):
        case 4:
            return not up.endswith("000") and (
                lex.has(f"w:{up}") or lex.has(f"o:{up}")
            )
        case 6:
            return lex.has(f"r:{up}") or (wram != up and lex.has(f"w:{wram}"))
        case _:
            return False


@final
@record
class Number:
    prefix: str
    start: int


def number_at(chars: str, *, index: int) -> Number | None:
    char = char_at(chars, index=index)
    word_start = not joins_word(char_at(chars, index=index - 1))
    hex_prefix = char_at(chars, index=index + 1) == "x" and word_start
    if char == "$":
        return Number(prefix="$", start=index + 1)
    if char == "0" and hex_prefix:
        return Number(prefix="0x", start=index + 2)
    return (
        Number(prefix="", start=index) if word_start and is_hex(char) else None
    )


def split_pair(chars: str, *, end: int) -> bool:
    rest = chars[end:].lstrip(", ")
    return rest.startswith("0x") and hex_run(rest, start=2) == OFFSET_DIGITS


def bank_form(chars: str, *, number: Number, end: int) -> bool:
    return (
        number.prefix == "$"
        and end - number.start == BANK_DIGITS
        and char_at(chars, index=end) == ":"
        and hex_run(chars, start=end + 1) == OFFSET_DIGITS
    )


def letters_and_digits(token: str) -> bool:
    return any(c.isdigit() for c in token) and any(c.isalpha() for c in token)


def plain_hit(
    lex: Lexicon,
    *,
    chars: str,
    number: Number,
    end: int,
) -> Hit | None:
    token = chars[number.start : end]
    run = end - number.start
    match number.prefix:
        case "$" if run >= OFFSET_DIGITS:
            return Hit(kind=Class.ADDRESS_FORM, detail=f"${token}")
        case "0x" if run == BANK_DIGITS:
            pair = split_pair(chars, end=end)
            hit = Hit(kind=Class.ADDRESS_FORM, detail=f"0x{token}, 0x…")
            return hit if pair else None
        case "" if not letters_and_digits(token):
            return None
        case _:
            hit = Hit(
                kind=Class.ADDRESS_KNOWN, detail=f"{number.prefix}{token}"
            )
            return hit if known(lex, token=token) else None


def hits_from(hit: Hit | None) -> FrozenList[Hit]:
    return FrozenList((hit,) if hit is not None else ())


def scan_number(
    lex: Lexicon,
    *,
    chars: str,
    index: int,
    number: Number,
) -> Jump[Hit]:
    end = number.start + hex_run(chars, start=number.start)
    after = char_at(chars, index=end)
    resume = max(end, index + 1)
    if joins_word(after) and after != ":":
        return Jump(resume=resume)
    if bank_form(chars, number=number, end=end):
        token = chars[number.start : end]
        return Jump(
            found=FrozenList((
                Hit(kind=Class.ADDRESS_FORM, detail=f"${token}:"),
            )),
            resume=end + BANK_FORM_LENGTH,
        )
    return Jump(
        found=hits_from(plain_hit(lex, chars=chars, number=number, end=end)),
        resume=resume,
    )


def number_step(lex: Lexicon, *, chars: str, index: int) -> Jump[Hit]:
    number = number_at(chars, index=index)
    if number is None:
        return Jump(resume=index + 1)
    return scan_number(lex, chars=chars, index=index, number=number)


def number_hits(lex: Lexicon, *, chars: str) -> Iterator[Hit]:
    def advance(jump: Jump[Hit], index: int) -> Jump[Hit]:
        return (
            jump.skipped()
            if jump.held(index)
            else number_step(lex, chars=chars, index=index)
        )

    positions = range(len(chars))
    jumps = accumulate(positions, advance, initial=Jump[Hit](resume=0))
    return (hit for jump in jumps for hit in jump.found)


def boundary(data: bytes, *, index: int) -> bool:
    return not CONTINUATION_FIRST <= data[index : index + 1] < CONTINUATION_END


def window_hashes(
    salted: int,
    *,
    data: bytes,
    start: int,
    longest: int,
) -> Iterator[tuple[int, int]]:
    values = accumulate(
        data[start : start + longest], hash_step, initial=salted
    )
    return (
        (offset, value)
        for offset, value in enumerate(islice(values, 1, None), start=1)
        if boundary(data, index=start + offset)
    )


def route_windows(
    lex: Lexicon,
    *,
    data: bytes,
) -> Iterator[tuple[tuple[int, int], str]]:
    salted = reduce(hash_step, f"{lex.salt}\0".encode(), FNV_OFFSET)
    longest = max((route.length for route in lex.routes), default=0)
    wanted = FrozenOrderedSet(
        (route.length, route.hash) for route in lex.routes
    )
    for start, _ in enumerate(data):
        hashes = (
            window_hashes(salted, data=data, start=start, longest=longest)
            if boundary(data, index=start)
            else ()
        )
        for length, value in hashes:
            if (length, value) in wanted:
                yield (length, value), data[start : start + length].decode()


def route_hits(lex: Lexicon, *, lower: str) -> Iterator[Hit]:
    windows = route_windows(lex, data=lower.encode())
    matches = FrozenList(windows)
    found = FrozenOrderedDict(reversed(matches))
    return (
        Hit(kind=Class.ROUTE, detail=window)
        for route in lex.routes
        if (window := found.get((route.length, route.hash))) is not None
    )


def line_hits(lex: Lexicon, *, line: str) -> Iterator[Hit]:
    lower = line.lower()
    yield from marker_hits(lower)
    yield from bank_hits(lower)
    yield from number_hits(lex, chars=line)
    yield from route_hits(lex, lower=lower)


def scan(lex: Lexicon, *, source_name: str, src: str) -> Iterator[Finding]:
    file = PurePosixPath(source_name)
    return (
        Finding(path=file, line=number, kind=hit.kind, detail=hit.detail)
        for number, line in enumerate(lines(src), start=1)
        for hit in line_hits(lex, line=line)
    )


def added(
    lex: Lexicon,
    *,
    source_name: str,
    start: str | None,
    head: str,
) -> Iterator[Finding]:
    before = (
        scan(lex, source_name=source_name, src=start)
        if start is not None
        else ()
    )
    seen = FrozenList(finding.key() for finding in before)
    after = FrozenList(scan(lex, source_name=source_name, src=head))
    keys = FrozenList(finding.key() for finding in after)
    return (
        finding
        for index, finding in enumerate(after)
        if keys[:index].count(finding.key()) >= seen.count(finding.key())
    )


def report(findings: OrderedSequence[Finding]) -> str:
    kinds = FrozenList(finding.kind for finding in findings)
    listed = "".join(f"{finding.text()}\n" for finding in findings)
    summary = ", ".join(f"{kind.label} {kinds.count(kind)}" for kind in Class)
    return f"{listed}counts: {summary}\n"


def utf8(data: bytes) -> str | None:
    found = catching(UnicodeDecodeError)(data.decode)("utf-8")
    return found.value if isinstance(found, Ok) else None


def must_decode(suffix: str, *, explicit: bool) -> bool:
    return explicit or suffix.lower() in SOURCE_SUFFIXES
