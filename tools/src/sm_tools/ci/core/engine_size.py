import re
from itertools import islice
from typing import Final, final
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record

SECTION_HEADER_BYTES: Final = 64
LISTED: Final = 10
NAME_CHARACTERS: Final = 100
SYMBOL_FIELDS: Final = 8
SECTION: Final = re.compile(
    r"\s*\[\s*\d+\]\s+(\S+)\s+(\S+)\s+[0-9a-f]+\s+[0-9a-f]+\s+([0-9a-f]+)\s+[0-9a-f]+\s+([A-Za-z]*)\s+\d+\s+\d+\s+\d+\s*"
)
SYMBOL_TABLE: Final = "Symbol table '"
LEADING: Final = re.compile(r"\w*")
PRIMITIVES: Final = FrozenOrderedSet((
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
OTHER: Final = "(other)"


@final
@record
class Section:
    name: str
    kind: str
    loaded: bool
    size: int

    def file_bytes(self) -> int:
        return 0 if self.kind == "NOBITS" else self.size


@final
@record
class Function:
    name: str
    size: int
    rust: str | None = None


@final
@record
class Elf:
    file_size: int
    sections: FrozenList[Section]
    functions: FrozenList[Function]

    def section_size(self, name: str) -> int:
        return sum(found.size for found in self.sections if found.name == name)


@final
@record
class Sizes:
    file: int
    stripped: int
    text: int
    rodata: int
    data: int
    bss: int

    def against(self, current: Sizes) -> FrozenList[SizeRow]:
        return FrozenList((
            SizeRow(name="File", before=self.file, after=current.file),
            SizeRow(
                name="Stripped", before=self.stripped, after=current.stripped
            ),
            SizeRow(name=".text", before=self.text, after=current.text),
            SizeRow(name=".rodata", before=self.rodata, after=current.rodata),
            SizeRow(name=".data", before=self.data, after=current.data),
            SizeRow(name=".bss", before=self.bss, after=current.bss),
        ))


@final
@record
class SizeRow:
    name: str
    before: int
    after: int


def section(line: str) -> Section | None:
    found = SECTION.fullmatch(line)
    if found is None:
        return None
    name, kind, size, flags = found.groups()
    return Section(
        name=name, kind=kind, loaded="A" in flags, size=int(size, 16)
    )


def readelf_sections(listing: str) -> FrozenList[Section]:
    found = (section(line) for line in listing.splitlines())
    return FrozenList(item for item in found if item is not None)


def function(line: str) -> Function | None:
    match line.split(maxsplit=SYMBOL_FIELDS - 1):
        case [_, _, size, "FUNC", _, _, _, name]:
            found = Function(name=name, size=int(size, 0))
            return found if found.size else None
        case _:
            return None


def readelf_symtab_functions(listing: str) -> FrozenList[Function]:
    tables = listing.split(SYMBOL_TABLE)
    symtab = next((part for part in tables if part.startswith(".symtab'")), "")
    found = (function(line) for line in symtab.splitlines())
    return FrozenList(item for item in found if item is not None)


def with_rust_names(
    found: Sequence[Function], *, shown: Sequence[str]
) -> FrozenList[Function]:
    return FrozenList(
        Function(
            name=item.name,
            size=item.size,
            rust=text if text != item.name else None,
        )
        for item, text in zip(found, shown, strict=True)
    )


def stripped_away(found: Section) -> bool:
    named = found.name == ".strtab" or found.name.startswith(".debug")
    return not found.loaded and (found.kind == "SYMTAB" or named)


def sizes(elf: Elf) -> Sizes:
    removed = FrozenList(item for item in elf.sections if stripped_away(item))
    dropped = (
        sum(item.file_bytes() for item in removed)
        + len(removed) * SECTION_HEADER_BYTES
    )
    return Sizes(
        file=elf.file_size,
        stripped=max(0, elf.file_size - dropped),
        text=elf.section_size(".text"),
        rodata=elf.section_size(".rodata"),
        data=elf.section_size(".data"),
        bss=elf.section_size(".bss"),
    )


def change(before: int, *, after: int) -> str:
    return f"+{after - before}" if after >= before else f"-{before - after}"


def readable(found: Function) -> str:
    name = found.rust or found.name
    cut = name[:NAME_CHARACTERS]
    return f"{cut}..." if len(name) > NAME_CHARACTERS else name


def crate_of(found: Function) -> str:
    if found.rust is None:
        return OTHER
    path = found.rust.lstrip("<&*").removeprefix("mut ").removeprefix("const ")
    if path.startswith(("[", "(")):
        return "core"
    leading = LEADING.match(path)
    name = leading.group() if leading is not None else ""
    return "core" if name in PRIMITIVES else name or OTHER


def by_size(row: tuple[str, int]) -> tuple[int, str]:
    name, size = row
    return -size, name


def by_crate(found: Sequence[Function]) -> FrozenList[tuple[str, int]]:
    owners = FrozenList((crate_of(item), item.size) for item in found)
    totals = FrozenOrderedSet(name for name, _ in owners)
    sized = (
        (name, sum(size for owner, size in owners if owner == name))
        for name in totals
    )
    return FrozenList(sorted(sized, key=by_size))


def largest(found: Sequence[Function]) -> FrozenList[Function]:
    ranked = sorted(found, key=lambda item: (-item.size, item.name))
    return FrozenList(ranked[:LISTED])


def report(baseline: Sizes, *, elf: Elf) -> str:
    rows = "".join(
        f"| {row.name} | {row.before} | {row.after} | {change(row.before, after=row.after)} |\n"
        for row in baseline.against(sizes(elf))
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
