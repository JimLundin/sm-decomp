from dataclasses import replace
from typing import Final

from std.collections import FrozenList

from sm_tools.core.ci.engine_size import (
    Elf,
    Function,
    Section,
    Sizes,
    by_crate,
    crate_of,
    largest,
    readable,
    readelf_sections,
    readelf_symtab_functions,
    report,
    sizes,
    with_rust_names,
)

SECTIONS: Final = """There are 9 section headers, starting at offset 0x1000:

Section Headers:
  [Nr] Name              Type            Address          Off    Size   ES Flg Lk Inf Al
  [ 0]                   NULL            0000000000000000 000000 000000 00      0   0  0
  [ 1] .text             PROGBITS        0000000000001000 001000 000020 00  AX  0   0 16
  [ 2] .rodata           PROGBITS        0000000000002000 002000 000010 00   A  0   0  8
  [ 3] .data             PROGBITS        0000000000003000 003000 000008 00  WA  0   0  8
  [ 4] .bss              NOBITS          0000000000003008 003008 000040 00  WA  0   0  8
  [ 5] .symtab           SYMTAB          0000000000000000 003008 000090 18      6   1  8
  [ 6] .strtab           STRTAB          0000000000000000 003098 000030 00      0   0  1
  [ 7] .shstrtab         STRTAB          0000000000000000 0030c8 000040 00      0   0  1
  [ 8] .debug_info       PROGBITS        0000000000000000 003108 00000a 00      0   0  1
Key to Flags:
  W (write), A (alloc), X (execute), M (merge), S (strings), I (info),
"""
SYMBOLS: Final = """
Symbol table '.dynsym' contains 2 entries:
   Num:    Value          Size Type    Bind   Vis      Ndx Name
     0: 0000000000000000     0 NOTYPE  LOCAL  DEFAULT  UND
     1: 0000000000000000    99 FUNC    GLOBAL DEFAULT    1 _RNvCs1_4game7dynamic

Symbol table '.symtab' contains 6 entries:
   Num:    Value          Size Type    Bind   Vis      Ndx Name
     0: 0000000000000000     0 NOTYPE  LOCAL  DEFAULT  UND
     1: 0000000000001000    20 FUNC    GLOBAL DEFAULT    1 _RNvCs1_4game4tick
     2: 0000000000001014     5 FUNC    LOCAL  DEFAULT    1 _RNvCs1_4game4draw
     3: 0000000000001019 0x186a0 FUNC    GLOBAL DEFAULT    1 _RNvCs1_7runtime3run
     4: 0000000000002000    16 OBJECT  GLOBAL DEFAULT    2 table
     5: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND memcpy@GLIBC_2.14 (2)
"""
SHOWN: Final = ("game::tick", "game::draw", "runtime::run")
FILE: Final = 20000


def elf() -> Elf:
    found = readelf_symtab_functions(SYMBOLS)
    return Elf(
        file_size=FILE,
        sections=FrozenList(readelf_sections(SECTIONS)),
        functions=with_rust_names(found, FrozenList(SHOWN)),
    )


def test_sizes_come_from_the_named_sections_and_stripping_drops_symbols_and_debug_info() -> (
    None
):
    found = readelf_sections(SECTIONS)
    assert len(found) == 8
    assert Section(name=".text", kind="PROGBITS", loaded=True, size=32) in found
    assert (
        Section(name=".symtab", kind="SYMTAB", loaded=False, size=0x90) in found
    )
    removed = 0x90 + 0x30 + 0xA + 3 * 64
    assert sizes(elf()) == Sizes(
        file=FILE, stripped=FILE - removed, text=32, rodata=16, data=8, bss=64
    )


def test_code_bytes_group_by_crate_and_count_only_sized_symtab_functions() -> (
    None
):
    found = elf().functions
    assert by_crate(found) == FrozenList((("runtime", 100000), ("game", 25)))
    names = FrozenList(readable(item) for item in largest(found))
    assert names == ("runtime::run", "game::tick", "game::draw")


def test_built_in_type_methods_count_as_core_and_unmangled_symbols_as_other() -> (
    None
):
    crates = FrozenList(
        crate_of(Function(name="mangled", size=1, rust=shown))
        for shown in (
            "<str>::trim",
            "<char>::is_assigned",
            "<[_]>::len",
            "<&mut u8 as core::fmt::Debug>::fmt",
            "game::tick",
            None,
        )
    )
    assert crates == ("core", "core", "core", "core", "game", "(other)")


def test_a_symbol_the_demangler_leaves_alone_shows_its_own_name() -> None:
    found = with_rust_names(
        FrozenList((Function(name="main", size=3),)), FrozenList(("main",))
    )
    assert found == FrozenList((Function(name="main", size=3),))
    assert (
        readable(Function(name="x", size=1, rust="a" * 101))
        == "a" * 100 + "..."
    )


def test_the_report_shows_each_size_against_the_baseline() -> None:
    current = elf()
    baseline = replace(sizes(current), text=40, bss=60)
    text = report(baseline, current)
    assert "| .text | 40 | 32 | -8 |" in text
    assert "| .bss | 60 | 64 | +4 |" in text
    assert "| .rodata | 16 | 16 | +0 |" in text
    assert "| `runtime::run` | 100000 |\n" in text
