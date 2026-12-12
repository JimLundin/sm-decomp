import re
from dataclasses import dataclass
from functools import partial
from typing import final
lazy from collections.abc import Iterator, Sequence

from std.collections import FrozenList, FrozenOrderedSet
from std.result import Err, Ok, collected
lazy from std.result import Result

ADDRESS_DIGITS = 4
MAX_U32 = (1 << 32) - 1
HEX = re.compile(r"[a-fA-F0-9]+")


def salted_hash(salt: str, item: str) -> int:
    value = 0xCBF29CE484222325
    for byte in f"{salt}\0{item}".encode():
        value = ((value ^ byte) * 0x100000001B3) & ((1 << 64) - 1)
    return value


def lines(text: str) -> Iterator[str]:
    *whole, last = text.split("\n")
    yield from (line.removesuffix("\r") for line in whole)
    if last:
        yield last


def literal(token: str) -> int | None:
    value, *_ = re.split(r"[ui]", token.replace("_", ""), maxsplit=1)
    try:
        numeric = (
            int(value, 0) if value.startswith(("0x", "0b")) else int(value)
        )
    except ValueError:
        return None
    return numeric if 0 <= numeric <= MAX_U32 else None


def quoted_parts(line: str) -> Iterator[str]:
    for quoted in line.split("`")[1::2]:
        yield from quoted.split(".")


@final
class Plain:
    def __init__(self) -> None:
        self.addresses = dict[str, None]()
        self.routes = dict[str, None]()

    def bank_log(self, src: str) -> None:
        bank = next(
            (
                match.group(1).upper()
                for line in lines(src)
                if (match := re.match(r"^[^$]*\$(..):", line))
            ),
            "",
        )
        for line in lines(src):
            heading = line.lstrip().removeprefix(";;; $")
            if heading != line.lstrip():
                self.heading(bank, heading)
                continue
            self.addresses |= dict.fromkeys(
                f"w:{match.group(1).upper()}"
                for match in re.finditer(r"\[\$7E:(.{4})", line)
            )

    def heading(self, bank: str, line: str) -> None:
        address, separator, _ = line.partition(": ")
        start, _, _ = address.partition("..")
        offset = start.upper()
        if (
            separator
            and len(offset) == ADDRESS_DIGITS
            and HEX.fullmatch(offset)
        ):
            found = (
                (f"o:{offset}", f"r:{bank}{offset}")
                if bank
                else (f"o:{offset}",)
            )
            self.addresses |= dict.fromkeys(found)

    def observer_rust(self, tokens: Sequence[str]) -> None:
        for index, token in enumerate(tokens):
            match (token, tokens[index + 1 : index + 3]):
                case ("offset", [":", number]):
                    if (value := literal(number)) is not None:
                        self.addresses |= {f"w:{value:04X}": None}
                case _:
                    pass

    def decode_notes(self, src: str) -> None:
        self.addresses |= dict.fromkeys(
            f"w:{part.upper()}"
            for line in lines(src)
            for part in quoted_parts(line)
            if len(part) == ADDRESS_DIGITS and HEX.fullmatch(part)
        )

    def contents(self, salt: str) -> tuple[dict[str, str], str]:
        files = {
            "addresses": "".join(
                f"{value:016x}\n"
                for value in sorted(
                    FrozenOrderedSet(
                        salted_hash(salt, item) for item in self.addresses
                    )
                )
            ),
            "routes": "".join(
                f"{len(marker.encode())} {salted_hash(salt, marker):016x}\n"
                for marker in self.routes
            ),
            "salt": f"{salt}\n",
        }
        summary = f"lexicon: {len(self.addresses)} addresses, {len(self.routes)} routes\n"
        return files, summary


@dataclass(frozen=True, slots=True)
class Route:
    length: int
    hash: int


@dataclass(frozen=True, slots=True)
class Lexicon:
    salt: str
    addresses: FrozenOrderedSet[int]
    routes: FrozenList[Route]

    def has(self, item: str) -> bool:
        return salted_hash(self.salt, item) in self.addresses


@dataclass(frozen=True, slots=True)
class BadHash:
    line: str

    def text(self) -> str:
        return f"bad hash {self.line}"


@dataclass(frozen=True, slots=True)
class BadRoute:
    line: str

    def text(self) -> str:
        return f"bad route {self.line}"


def parse_hash(line: str) -> Result[int, BadHash]:
    return Ok(int(line, 16)) if HEX.fullmatch(line) else Err(BadHash(line))


def parse_route(line: str) -> Result[Route, BadRoute]:
    length, separator, digest = line.partition(" ")
    match parse_hash(digest):
        case Ok(value) if separator and length.isdigit():
            return Ok(Route(int(length), value))
        case _:
            return Err(BadRoute(line))


def parse_lexicon(
    salt: str, addresses: str, routes: str
) -> Result[Lexicon, BadHash | BadRoute]:
    hashes = collected(parse_hash(line) for line in lines(addresses) if line)
    parsed = collected(parse_route(line) for line in lines(routes) if line)
    return (hashes & parsed) >> partial(lexicon, salt.strip())


def lexicon(
    salt: str, parts: tuple[FrozenList[int], FrozenList[Route]]
) -> Lexicon:
    hashes, routes = parts
    return Lexicon(salt, FrozenOrderedSet(hashes), routes)
