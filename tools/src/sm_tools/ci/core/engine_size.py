import re
from collections import Counter
from dataclasses import dataclass
from itertools import islice
lazy from collections.abc import Sequence

from ordered.types import FrozenList, FrozenOrderedSet

from sm_tools.ci.core.rust_symbols import demangle

HEADER_BYTES = 64
SECTION_HEADER_BYTES = 64
SYMBOL_BYTES = 24
IDENT = b"\x7fELF\x02\x01"
SHT_SYMTAB = 2
SHT_NOBITS = 8
SHF_ALLOC = 2
STT_FUNC = 2
TYPE_MASK = 0xF
LISTED = 10
NAME_CHARACTERS = 100
LEADING = re.compile(r"\w*")
PRIMITIVES = FrozenOrderedSet((
    "bool",
    "char",
    "str",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "usize",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "isize",
    "f32",
    "f64",
))
OTHER = "(other)"


@dataclass(frozen=True, slots=True)
class Section:
    name: str
    kind: int
    loaded: bool
    size: int
    start: int
    end: int
    link: int

    def file_bytes(self) -> int:
        return 0 if self.kind == SHT_NOBITS else self.size


@dataclass(frozen=True, slots=True)
class Function:
    name: str
    size: int


@dataclass(frozen=True, slots=True)
class Elf:
    file_size: int
    sections: FrozenList[Section]
    functions: FrozenList[Function]

    def section_size(self, name: str) -> int:
        return sum(found.size for found in self.sections if found.name == name)


@dataclass(frozen=True, slots=True)
class Sizes:
    file: int
    stripped: int
    text: int
    rodata: int
    data: int
    bss: int

    def rows(self) -> FrozenList[tuple[str, int]]:
        return FrozenList((
            ("File", self.file),
            ("Stripped", self.stripped),
            (".text", self.text),
            (".rodata", self.rodata),
            (".data", self.data),
            (".bss", self.bss),
        ))


def number(data: bytes, at: int, size: int) -> int:
    chunk = data[at : at + size]
    if len(chunk) != size:
        message = f"truncated at byte {at}"
        raise ValueError(message)
    return int.from_bytes(chunk, "little")


def string_at(table: bytes, at: int) -> str:
    if at > len(table):
        message = f"string {at} outside its table"
        raise ValueError(message)
    text, _, _ = table[at:].partition(b"\0")
    return text.decode("utf-8", errors="replace")


def contents(data: bytes, section: Section) -> bytes:
    if section.end > len(data):
        message = f"{section.name} lies outside the file"
        raise ValueError(message)
    return data[section.start : section.end]


def section(header: bytes, names: bytes | None) -> Section:
    kind = number(header, 4, 4)
    offset = number(header, 24, 8)
    size = number(header, 32, 8)
    length = 0 if kind == SHT_NOBITS else size
    return Section(
        string_at(names, number(header, 0, 4)) if names is not None else "",
        kind,
        bool(number(header, 8, 8) & SHF_ALLOC),
        size,
        offset,
        offset + length,
        number(header, 40, 4),
    )


def headers(data: bytes) -> FrozenList[bytes]:
    entry = number(data, 0x3A, 2)
    if entry != SECTION_HEADER_BYTES:
        message = f"section headers of {entry} bytes"
        raise ValueError(message)
    start = number(data, 0x28, 8)
    end = start + number(data, 0x3C, 2) * entry
    if end > len(data):
        message = "section table lies outside the file"
        raise ValueError(message)
    return FrozenList(data[at : at + entry] for at in range(start, end, entry))


def sections(data: bytes) -> FrozenList[Section]:
    table = headers(data)
    named = next(islice(table, number(data, 0x3E, 2), None), None)
    if named is None:
        message = "no section name table"
        raise ValueError(message)
    names = contents(data, section(named, None))
    return FrozenList(section(header, names) for header in table)


def nth[Item](items: Sequence[Item], at: int, what: str) -> Item:
    found = next(islice(items, at, None), None)
    if found is None:
        message = f"{what} missing"
        raise ValueError(message)
    return found


def function(entry: bytes, names: bytes) -> Function | None:
    size = number(entry, 16, 8)
    kind = number(entry, 4, 1) & TYPE_MASK
    if kind != STT_FUNC or not size:
        return None
    return Function(string_at(names, number(entry, 0, 4)), size)


def functions(data: bytes, found: Sequence[Section]) -> FrozenList[Function]:
    symbols = next((item for item in found if item.kind == SHT_SYMTAB), None)
    if symbols is None:
        return FrozenList()
    names = contents(data, nth(found, symbols.link, "symbol names"))
    table = contents(data, symbols)
    whole = len(table) - len(table) % SYMBOL_BYTES
    entries = (
        function(table[at : at + SYMBOL_BYTES], names)
        for at in range(0, whole, SYMBOL_BYTES)
    )
    return FrozenList(entry for entry in entries if entry is not None)


def parse(data: bytes) -> Elf:
    if not data.startswith(IDENT) or len(data) < HEADER_BYTES:
        message = "not a 64-bit little-endian ELF file"
        raise ValueError(message)
    found = sections(data)
    return Elf(len(data), found, functions(data, found))


def stripped_away(found: Section) -> bool:
    named = found.name == ".strtab" or found.name.startswith(".debug")
    return not found.loaded and (found.kind == SHT_SYMTAB or named)


def sizes(elf: Elf) -> Sizes:
    removed = FrozenList(item for item in elf.sections if stripped_away(item))
    dropped = sum(item.file_bytes() for item in removed)
    dropped += len(removed) * SECTION_HEADER_BYTES
    return Sizes(
        elf.file_size,
        max(0, elf.file_size - dropped),
        elf.section_size(".text"),
        elf.section_size(".rodata"),
        elf.section_size(".data"),
        elf.section_size(".bss"),
    )


def change(before: int, after: int) -> str:
    return f"+{after - before}" if after >= before else f"-{before - after}"


def readable(found: Function) -> str:
    name = demangle(found.name) or found.name
    cut = name[:NAME_CHARACTERS]
    return f"{cut}..." if len(name) > NAME_CHARACTERS else name


def crate_of(symbol: str) -> str:
    demangled = demangle(symbol)
    if demangled is None:
        return OTHER
    path = demangled.lstrip("<&*").removeprefix("mut ").removeprefix("const ")
    if path.startswith(("[", "(")):
        return "core"
    leading = LEADING.match(path)
    name = leading.group() if leading is not None else ""
    return "core" if name in PRIMITIVES else name or OTHER


def by_size(row: tuple[str, int]) -> tuple[int, str]:
    name, size = row
    return -size, name


def by_crate(found: Sequence[Function]) -> FrozenList[tuple[str, int]]:
    owners = FrozenList((crate_of(item.name), item.size) for item in found)
    totals = Counter(name for name, _ in owners)
    sized = (
        (name, sum(size for owner, size in owners if owner == name))
        for name in totals
    )
    return FrozenList(sorted(sized, key=by_size))


def largest(found: Sequence[Function]) -> FrozenList[Function]:
    ranked = sorted(found, key=lambda item: (-item.size, item.name))
    return FrozenList(ranked[:LISTED])


def report(baseline: Sizes, elf: Elf) -> str:
    current = sizes(elf)
    rows = "".join(
        f"| {name} | {before} | {after} | {change(before, after)} |\n"
        for (name, before), (_, after) in zip(
            baseline.rows(), current.rows(), strict=True
        )
    )
    crates = "".join(
        f"| {name} | {size} |\n"
        for name, size in islice(by_crate(elf.functions), LISTED)
    )
    named = "".join(
        f"| `{readable(item)}` | {item.size} |\n"
        for item in largest(elf.functions)
    )
    return f"## Engine size\n\n| Bytes | Baseline | This build | Change |\n|---|---:|---:|---:|\n{rows}\n### Largest crates by code bytes\n\n| Crate | Bytes |\n|---|---:|\n{crates}\n### Largest functions\n\n| Function | Bytes |\n|---|---:|\n{named}"
