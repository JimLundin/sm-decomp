from dataclasses import dataclass, replace

import pytest
from ordered.types import FrozenList

from sm_tools.ci.core.engine_size import (
    Sizes,
    by_crate,
    crate_of,
    largest,
    parse,
    readable,
    report,
    sizes,
)
from sm_tools.ci.core.rust_symbols import demangle

NAMES = (
    b"\0.text\0.rodata\0.data\0.bss\0.symtab\0.strtab\0.shstrtab\0.debug_info\0"
)
SYMBOL_NAMES = b"\0_RNvCs1_4game4tick\0_RNvCs1_4game4draw\0_RNvCs1_7runtime3run\0table\0empty\0"
SYMBOL = 24
HEADER = 64
DEBUG = 10
NAMES_INDEX = 7


@dataclass(frozen=True, slots=True)
class Part:
    name: str
    kind: int
    flags: int
    contents: bytes
    size: int = -1
    link: int = 0


def offset_in(table: bytes, name: str) -> int:
    return table.index(b"\0" + name.encode() + b"\0") + 1


def symbol(name: str, info: int, size: int) -> bytes:
    return b"".join((
        offset_in(SYMBOL_NAMES, name).to_bytes(4, "little"),
        bytes((info, 0, 1, 0)),
        (0).to_bytes(8, "little"),
        size.to_bytes(8, "little"),
    ))


def header(part: Part, at: int) -> bytes:
    name = offset_in(NAMES, part.name) if part.name else 0
    size = part.size if part.size >= 0 else len(part.contents)
    return b"".join((
        name.to_bytes(4, "little"),
        part.kind.to_bytes(4, "little"),
        part.flags.to_bytes(8, "little"),
        (0).to_bytes(8, "little"),
        at.to_bytes(8, "little"),
        size.to_bytes(8, "little"),
        part.link.to_bytes(4, "little"),
        bytes(20),
    ))


def fixture() -> bytes:
    symbols = b"".join((
        bytes(SYMBOL),
        symbol("_RNvCs1_4game4tick", 0x12, 20),
        symbol("_RNvCs1_4game4draw", 0x02, 5),
        symbol("_RNvCs1_7runtime3run", 0x12, 7),
        symbol("table", 0x11, 16),
        symbol("empty", 0x12, 0),
    ))
    parts = (
        Part("", 0, 0, b""),
        Part(".text", 1, 6, b"\x90" * 32),
        Part(".rodata", 1, 2, b"\x01" * 16),
        Part(".data", 1, 3, b"\x02" * 8),
        Part(".bss", 8, 3, b"", 64),
        Part(".symtab", 2, 0, symbols, link=6),
        Part(".strtab", 3, 0, SYMBOL_NAMES),
        Part(".shstrtab", 3, 0, NAMES),
        Part(".debug_info", 1, 0, b"\x03" * DEBUG),
    )
    body = b""
    headers = b""
    for part in parts:
        headers += header(part, HEADER + len(body))
        body += part.contents
    table = HEADER + len(body)
    start = bytearray(HEADER)
    start[:6] = b"\x7fELF\x02\x01"
    start[0x28:0x30] = table.to_bytes(8, "little")
    start[0x3A:0x3C] = HEADER.to_bytes(2, "little")
    start[0x3C:0x3E] = len(parts).to_bytes(2, "little")
    start[0x3E:0x40] = NAMES_INDEX.to_bytes(2, "little")
    return bytes(start) + body + headers


def test_sizes_come_from_the_named_sections_and_stripping_drops_symbols_and_debug_info() -> (
    None
):
    data = fixture()
    removed = len(SYMBOL_NAMES) + 6 * SYMBOL + DEBUG + 3 * HEADER
    assert sizes(parse(data)) == Sizes(
        len(data), len(data) - removed, 32, 16, 8, 64
    )


def test_code_bytes_group_by_crate_and_count_only_sized_functions() -> None:
    elf = parse(fixture())
    assert by_crate(elf.functions) == FrozenList((("game", 25), ("runtime", 7)))
    names = [readable(found) for found in largest(elf.functions)]
    assert names == ["game::tick", "runtime::run", "game::draw"]


def test_built_in_type_methods_count_as_core_and_unmangled_symbols_as_other() -> (
    None
):
    crates = [
        crate_of(name)
        for name in (
            "_RNvMNtCs1_4core3stre4trim",
            "_RNvMNtNtCs1_4core4char7methodsc11is_assigned",
            "_RNvMNtCs1_4core5sliceSh3len",
            "_RNvCs1_4game4tick",
            "_ZN4core3fmt5write17h0123456789abcdefE",
            "main",
            "memcpy",
        )
    ]
    assert crates == [
        "core",
        "core",
        "core",
        "game",
        "core",
        "(other)",
        "(other)",
    ]


def test_symbols_read_as_rustc_demangle_prints_them_without_hashes() -> None:
    for mangled, shown in (
        ("_ZN4core3fmt5write17h0123456789abcdefE", "core::fmt::write"),
        ("_ZN3foo3barE.llvm.1A2B", "foo::bar"),
        ("_ZN3foo3barE.cold", "foo::bar.cold"),
        (
            "_ZN4core3ptr23drop_in_place$LT$u8$GT$E",
            "core::ptr::drop_in_place<u8>",
        ),
        (
            "_RNvXs_NtCs1_5alloc6stringNtB4_6StringNtNtCs2_4core3fmt7Display3fmt",
            "<alloc::string::String as core::fmt::Display>::fmt",
        ),
        ("_RNCNvCs1_4game4tick0", "game::tick::{closure#0}"),
        ("_RINvCs1_4game3mapTRhjEE", "game::map::<(&u8, usize)>"),
        ("_RINvCs1_4game3mapThEE", "game::map::<(u8,)>"),
        ("_RINvCs1_4game3mapAhj4_E", "game::map::<[u8; 4]>"),
    ):
        assert demangle(mangled) == shown, mangled
    assert demangle("_ZN3foo3barE junk") is None
    assert demangle("main") is None


def test_the_report_shows_each_size_against_the_baseline() -> None:
    elf = parse(fixture())
    baseline = replace(sizes(elf), text=40, bss=60)
    text = report(baseline, elf)
    assert "| .text | 40 | 32 | -8 |" in text
    assert "| .bss | 60 | 64 | +4 |" in text
    assert "| .rodata | 16 | 16 | +0 |" in text


def test_a_file_that_is_not_a_whole_elf_is_refused() -> None:
    with pytest.raises(ValueError, match="not a 64-bit little-endian ELF"):
        _ = parse(b"#!/bin/sh\n")
    with pytest.raises(ValueError, match="outside the file"):
        _ = parse(fixture()[:-1])
