import re
from functools import reduce
from re import finditer, split
from typing import Final, final
lazy from collections.abc import Iterable, Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSequence,
)
from std.record import record
from std.result import Ok, catching

ADDRESS_DIGITS: Final = 4
MAX_U32: Final = (1 << 32) - 1
HEX: Final = re.compile(r"[a-fA-F0-9]+")
FNV_OFFSET: Final = 0xCBF29CE484222325
FNV_PRIME: Final = 0x100000001B3
U64_MASK: Final = (1 << 64) - 1


def hash_step(value: int, byte: int) -> int:
    return ((value ^ byte) * FNV_PRIME) & U64_MASK


def salted_hash(salt: str, *, item: str) -> int:
    return reduce(hash_step, f"{salt}\0{item}".encode(), FNV_OFFSET)


def lines(text: str) -> Iterator[str]:
    *whole, last = text.split("\n")
    yield from (line.removesuffix("\r") for line in whole)
    if last:
        yield last


def literal(token: str) -> int | None:
    value, *_ = split(r"[ui]", token.replace("_", ""), maxsplit=1)
    base = 0 if value.startswith(("0x", "0b")) else 10
    match catching(ValueError)(int)(value, base):
        case Ok(number) if 0 <= number <= MAX_U32:
            return number
        case _:
            return None


def quoted_parts(line: str) -> Iterator[str]:
    for quoted in line.split("`")[1::2]:
        yield from quoted.split(".")


def heading_addresses(line: str, *, bank: str) -> Iterator[str]:
    address, separator, _ = line.partition(": ")
    start, _, _ = address.partition("..")
    offset = start.upper()
    if not (
        separator and len(offset) == ADDRESS_DIGITS and HEX.fullmatch(offset)
    ):
        return
    yield f"o:{offset}"
    if bank:
        yield f"r:{bank}{offset}"


def log_line_addresses(line: str, *, bank: str) -> Iterator[str]:
    heading = line.lstrip().removeprefix(";;; $")
    if heading != line.lstrip():
        yield from heading_addresses(heading, bank=bank)
        return
    yield from (
        f"w:{match.group(1).upper()}"
        for match in finditer(r"\[\$7E:(.{4})", line)
    )


def offset_address(tokens: OrderedSequence[str], *, index: int) -> int | None:
    match tokens[index : index + 3]:
        case ["offset", ":", number]:
            return literal(number)
        case _:
            return None


@final
class Plain:
    def __init__(self) -> None:
        self.addresses: FrozenOrderedSet[str] = FrozenOrderedSet()
        self.routes: FrozenOrderedSet[str] = FrozenOrderedSet()

    def _addressed(self, found: Iterable[str]) -> None:
        self.addresses = FrozenOrderedSet(*self.addresses, *found)

    def routed(self, markers: OrderedSequence[str]) -> None:
        self.routes = FrozenOrderedSet(*self.routes, *markers)

    def bank_log(self, src: str) -> None:
        bank = next(
            (
                match.group(1).upper()
                for line in lines(src)
                if (match := re.match(r"^[^$]*\$(..):", line))
            ),
            "",
        )
        self._addressed(
            address
            for line in lines(src)
            for address in log_line_addresses(line, bank=bank)
        )

    def observer_rust(self, tokens: OrderedSequence[str]) -> None:
        values = (
            offset_address(tokens, index=index) for index in range(len(tokens))
        )
        self._addressed(
            f"w:{value:04X}" for value in values if value is not None
        )

    def decode_notes(self, src: str) -> None:
        self._addressed(
            f"w:{part.upper()}"
            for line in lines(src)
            for part in quoted_parts(line)
            if len(part) == ADDRESS_DIGITS and HEX.fullmatch(part)
        )

    def contents(self, salt: str) -> tuple[FrozenOrderedDict[str, str], str]:
        files = FrozenOrderedDict.of({
            "addresses": "".join(
                f"{value:016x}\n"
                for value in sorted(
                    FrozenOrderedSet.of(
                        salted_hash(salt, item=item) for item in self.addresses
                    )
                )
            ),
            "routes": "".join(
                f"{len(marker.encode())} {salted_hash(salt, item=marker):016x}\n"
                for marker in self.routes
            ),
            "salt": f"{salt}\n",
        })
        summary = f"lexicon: {len(self.addresses)} addresses, {len(self.routes)} routes\n"
        return files, summary


@final
@record
class Route:
    length: int
    hash: int


@final
@record
class Lexicon:
    salt: str
    addresses: FrozenOrderedSet[int]
    routes: FrozenList[Route]

    def has(self, item: str) -> bool:
        return salted_hash(self.salt, item=item) in self.addresses


def parse_hash(text: str) -> int | str:
    return int(text, 16) if HEX.fullmatch(text) else f"bad hash {text}"


def parse_route(line: str) -> Route | str:
    length, separator, digest = line.partition(" ")
    match parse_hash(digest):
        case int(value) if separator and length.isdigit():
            return Route(length=int(length), hash=value)
        case _:
            return f"bad route {line}"


def parse_lexicon(salt: str, *, addresses: str, routes: str) -> Lexicon | str:
    hashes = FrozenList.of(
        parse_hash(line) for line in lines(addresses) if line
    )
    parsed = FrozenList.of(parse_route(line) for line in lines(routes) if line)
    error = next(
        (found for found in (*hashes, *parsed) if isinstance(found, str)), None
    )
    if error is not None:
        return error
    return Lexicon(
        salt=salt.strip(),
        addresses=FrozenOrderedSet.of(
            value for value in hashes if isinstance(value, int)
        ),
        routes=FrozenList.of(
            route for route in parsed if isinstance(route, Route)
        ),
    )
