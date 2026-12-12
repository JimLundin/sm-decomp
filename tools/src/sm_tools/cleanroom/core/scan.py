import re
from collections import Counter
from dataclasses import dataclass
from enum import StrEnum
from itertools import pairwise
lazy from collections.abc import Iterator, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.cleanroom.core.lexicon import Lexicon, lines

HEX_DIGIT = re.compile(r"[0-9A-Fa-f]")
MARKERS = FrozenList(("romaddress::new(", "source::bank(", "lorom::", "lorom("))
BANKS = FrozenOrderedSet(("bank", "banks"))
BANK_DIGITS = 2
OFFSET_DIGITS = 4
BANK_FORM_LENGTH = 5
WORD_JOINERS = FrozenOrderedSet("_.")
FNV_PRIME = 0x100000001B3
FNV_MASK = (1 << 64) - 1
FNV_OFFSET = 0xCBF29CE484222325
CONTINUATION_FIRST = b"\x80"
CONTINUATION_END = b"\xc0"


SOURCE_SUFFIXES = FrozenOrderedSet((".rs", ".md", ".toml"))


class Class(StrEnum):
    ADDRESS_FORM = "address-form"
    ADDRESS_KNOWN = "address-known"
    ROUTE = "route"


@dataclass(frozen=True, slots=True)
class Finding:
    path: str
    line: int
    kind: Class
    detail: str

    def text(self) -> str:
        return f"{self.path}:{self.line}: {self.kind}: {self.detail}"


@dataclass(frozen=True, slots=True)
class Hit:
    kind: Class
    detail: str


def is_hex(char: str) -> bool:
    return HEX_DIGIT.fullmatch(char) is not None


def hex_run(chars: str, start: int) -> int:
    run = 0
    while is_hex(chars[start + run : start + run + 1]):
        run += 1
    return run


def char_at(chars: str, index: int) -> str:
    return chars[index : index + 1] if index >= 0 else ""


def joins_word(char: str) -> bool:
    return char.isalnum() or char in WORD_JOINERS


def marker_hits(lower: str) -> Iterator[Hit]:
    return (
        Hit(Class.ADDRESS_FORM, marker.rstrip("(:"))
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


def words(lower: str) -> FrozenList[str]:
    return FrozenList(
        lower[start + 1 : end] for start, end in pairwise(separators(lower))
    )


def bank_hits(lower: str) -> Iterator[Hit]:
    for first, second in pairwise(words(lower)):
        digits = second.lstrip("$")
        bank = len(digits) == BANK_DIGITS and all(is_hex(c) for c in digits)
        if first in BANKS and bank:
            yield Hit(Class.ADDRESS_FORM, f"bank {second}")


def known(lex: Lexicon, token: str) -> bool:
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


@dataclass(frozen=True, slots=True)
class Number:
    prefix: str
    start: int


def number_at(chars: str, index: int) -> Number | None:
    char = char_at(chars, index)
    word_start = not joins_word(char_at(chars, index - 1))
    hex_prefix = char_at(chars, index + 1) == "x" and word_start
    if char == "$":
        return Number("$", index + 1)
    if char == "0" and hex_prefix:
        return Number("0x", index + 2)
    return Number("", index) if word_start and is_hex(char) else None


def split_pair(chars: str, end: int) -> bool:
    rest = chars[end:].lstrip(", ")
    return rest.startswith("0x") and hex_run(rest, 2) == OFFSET_DIGITS


def bank_form(chars: str, number: Number, end: int) -> bool:
    return (
        number.prefix == "$"
        and end - number.start == BANK_DIGITS
        and char_at(chars, end) == ":"
        and hex_run(chars, end + 1) == OFFSET_DIGITS
    )


def letters_and_digits(token: str) -> bool:
    return any(c.isdigit() for c in token) and any(c.isalpha() for c in token)


def plain_hit(lex: Lexicon, chars: str, number: Number, end: int) -> Hit | None:
    token = chars[number.start : end]
    run = end - number.start
    match number.prefix:
        case "$" if run >= OFFSET_DIGITS:
            return Hit(Class.ADDRESS_FORM, f"${token}")
        case "0x" if run == BANK_DIGITS:
            pair = split_pair(chars, end)
            return Hit(Class.ADDRESS_FORM, f"0x{token}, 0x…") if pair else None
        case "" if not letters_and_digits(token):
            return None
        case _:
            hit = Hit(Class.ADDRESS_KNOWN, f"{number.prefix}{token}")
            return hit if known(lex, token) else None


@dataclass(frozen=True, slots=True)
class Scanned:
    hit: Hit | None
    resume: int


def scan_number(
    lex: Lexicon, chars: str, index: int, number: Number
) -> Scanned:
    end = number.start + hex_run(chars, number.start)
    after = char_at(chars, end)
    resume = max(end, index + 1)
    if joins_word(after) and after != ":":
        return Scanned(None, resume)
    if bank_form(chars, number, end):
        token = chars[number.start : end]
        return Scanned(
            Hit(Class.ADDRESS_FORM, f"${token}:"), end + BANK_FORM_LENGTH
        )
    return Scanned(plain_hit(lex, chars, number, end), resume)


def number_hits(lex: Lexicon, chars: str) -> Iterator[Hit]:
    index = 0
    while index < len(chars):
        number = number_at(chars, index)
        scanned = (
            scan_number(lex, chars, index, number)
            if number is not None
            else Scanned(None, index + 1)
        )
        yield from (scanned.hit,) if scanned.hit is not None else ()
        index = scanned.resume


def boundary(data: bytes, index: int) -> bool:
    return not CONTINUATION_FIRST <= data[index : index + 1] < CONTINUATION_END


def fnv(value: int, data: bytes) -> int:
    for byte in data:
        value = ((value ^ byte) * FNV_PRIME) & FNV_MASK
    return value


def window_hashes(
    salted: int, data: bytes, start: int, longest: int
) -> Iterator[tuple[int, int]]:
    value = salted
    for offset, byte in enumerate(data[start : start + longest], start=1):
        value = ((value ^ byte) * FNV_PRIME) & FNV_MASK
        if boundary(data, start + offset):
            yield offset, value


def route_windows(
    lex: Lexicon, data: bytes
) -> Iterator[tuple[tuple[int, int], str]]:
    salted = fnv(FNV_OFFSET, f"{lex.salt}\0".encode())
    longest = max((route.length for route in lex.routes), default=0)
    wanted = FrozenOrderedSet(
        (route.length, route.hash) for route in lex.routes
    )
    for start, _ in enumerate(data):
        hashes = (
            window_hashes(salted, data, start, longest)
            if boundary(data, start)
            else ()
        )
        for length, value in hashes:
            if (length, value) in wanted:
                yield (length, value), data[start : start + length].decode()


def route_hits(lex: Lexicon, lower: str) -> Iterator[Hit]:
    found = FrozenOrderedDict(
        reversed(FrozenList(route_windows(lex, lower.encode())))
    )
    return (
        Hit(Class.ROUTE, window)
        for route in lex.routes
        if (window := found.get((route.length, route.hash))) is not None
    )


def line_hits(lex: Lexicon, line: str) -> Iterator[Hit]:
    lower = line.lower()
    yield from marker_hits(lower)
    yield from bank_hits(lower)
    yield from number_hits(lex, line)
    yield from route_hits(lex, lower)


def scan(lex: Lexicon, path: str, src: str) -> FrozenList[Finding]:
    return FrozenList(
        Finding(path, number, hit.kind, hit.detail)
        for number, line in enumerate(lines(src), start=1)
        for hit in line_hits(lex, line)
    )


def added(
    lex: Lexicon, path: str, start: str | None, head: str
) -> FrozenList[Finding]:
    before = scan(lex, path, start) if start is not None else FrozenList()
    seen = Counter((finding.kind, finding.detail) for finding in before)
    after = scan(lex, path, head)
    keys = FrozenList((finding.kind, finding.detail) for finding in after)
    return FrozenList(
        finding
        for index, (finding, key) in enumerate(zip(after, keys, strict=True))
        if keys[:index].count(key) >= seen.get(key, 0)
    )


def report(findings: Sequence[Finding]) -> str:
    counts = Counter(finding.kind for finding in findings)
    listed = "".join(f"{finding.text()}\n" for finding in findings)
    summary = ", ".join(f"{kind} {counts.get(kind, 0)}" for kind in Class)
    return f"{listed}counts: {summary}\n"


def utf8(data: bytes) -> str | None:
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError:
        return None


def must_decode(suffix: str, *, explicit: bool) -> bool:
    return explicit or suffix.lower() in SOURCE_SUFFIXES
