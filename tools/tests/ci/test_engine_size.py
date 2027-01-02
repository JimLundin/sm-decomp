from json import dumps
from os import environ, pathsep
from pathlib import Path
from sys import executable
from typing import Final

import pytest
from checks.runtime.process import ProcessResult, run
from std.collections import FrozenList, FrozenOrderedDict
from std.record import amend, to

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
from sm_tools.shell.interfaces.ci import engine_size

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
        sections=FrozenList.of(readelf_sections(SECTIONS)),
        functions=with_rust_names(found, FrozenList.of(SHOWN)),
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
    assert by_crate(found) == FrozenList(("runtime", 100000), ("game", 25))
    names = FrozenList.of(readable(item) for item in largest(found))
    assert names == ("runtime::run", "game::tick", "game::draw")


def test_built_in_type_methods_count_as_core_and_unmangled_symbols_as_other() -> (
    None
):
    crates = FrozenList.of(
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
        FrozenList(Function(name="main", size=3)),
        FrozenList("main"),
    )
    assert found == FrozenList(Function(name="main", size=3))
    assert (
        readable(Function(name="x", size=1, rust="a" * 101))
        == "a" * 100 + "..."
    )


def test_the_report_shows_each_size_against_the_baseline() -> None:
    current = elf()
    baseline = amend(sizes(current), to(Sizes, text=40, bss=60))
    text = report(baseline, current)
    assert "| .text | 40 | 32 | -8 |" in text
    assert "| .bss | 60 | 64 | +4 |" in text
    assert "| .rodata | 16 | 16 | +0 |" in text
    assert "| `runtime::run` | 100000 |\n" in text


def artifact(path_text: str) -> str:
    return (
        '{"reason": "compiler-artifact",'
        '"target": {"name": "super-metroid", "kind": ["bin"]},'
        f'"executable": {dumps(path_text)}}}'
    )


def fake_command(path: Path, script: str) -> None:
    _ = path.write_text(f"#!/bin/sh\n{script}", encoding="utf-8")
    path.chmod(0o755)


def measure(
    tmp_path: Path,
    binary: Path,
    *,
    cargo_status: int,
) -> ProcessResult:
    fake_command(
        tmp_path / "cargo",
        f"""printf '%s\\n' '{artifact(str(binary))}'
printf '%s\\n' 'cargo stderr' >&2
exit {cargo_status}
""",
    )
    return run(
        executable,
        "-m",
        "sm_tools.shell.interfaces.commands.engine_size",
        "--write",
        cwd=str(tmp_path),
        env=FrozenOrderedDict.of({
            **environ,
            "PATH": pathsep.join((str(tmp_path), environ.get("PATH", ""))),
        }),
    )


def baseline_in(tmp_path: Path) -> Path:
    baseline = tmp_path / "scenarios/engine-size.toml"
    baseline.parent.mkdir()
    return baseline


def test_build_report_measures_cargos_executable_with_a_stale_default(
    tmp_path: Path,
) -> None:
    default = tmp_path / "target/release/super-metroid"
    default.parent.mkdir(parents=True)
    _ = default.write_bytes(b"stale")
    binary = tmp_path / "external target/release/super-metroid"
    binary.parent.mkdir(parents=True)
    _ = binary.write_bytes(b"new binary")
    baseline = baseline_in(tmp_path)
    fake_command(
        tmp_path / "readelf",
        f"""[ "$3" = "{binary}" ] || exit 2
if [ "$1" = "--syms" ]; then
cat <<'SYMBOLS'
{SYMBOLS}
SYMBOLS
else
cat <<'SECTIONS'
{SECTIONS}
SECTIONS
fi
""",
    )
    result = measure(tmp_path, binary, cargo_status=0)
    assert result.returncode == 0
    assert "| File | 10 | 10 | +0 |" in result.stdout
    assert baseline.read_text(encoding="utf-8").startswith("file = 10\n")


def test_failed_cargo_never_writes_the_report(tmp_path: Path) -> None:
    baseline = baseline_in(tmp_path)
    result = measure(tmp_path, tmp_path / "super-metroid", cargo_status=101)
    assert result.returncode == 101
    assert "cargo stderr" in result.stderr
    assert not result.stdout
    assert not baseline.exists()


def test_cargo_ignores_non_json_and_unrelated_messages() -> None:
    stdout = "\n".join((
        "non-JSON build output",
        '{"reason": "compiler-artifact", "executable": null}',
        artifact("/redirected target/release/super-metroid"),
        '{"reason": "build-finished", "success": true}',
    )).encode()
    assert engine_size.built_binary(stdout) == Path(
        "/redirected target/release/super-metroid"
    )


@pytest.mark.parametrize("count", FrozenList(0, 2))
def test_cargo_must_report_one_engine_executable(count: int) -> None:
    output = "\n".join(
        artifact(f"/target-{index}/release/super-metroid")
        for index in range(count)
    ).encode()

    with pytest.raises(ValueError, match=f"reported {count} executables"):
        _ = engine_size.built_binary(output)


@pytest.mark.parametrize(
    "path_text", FrozenList("", "--help", "target/release/super-metroid")
)
def test_cargo_must_report_an_absolute_engine_executable(
    path_text: str,
) -> None:
    with pytest.raises(ValueError, match="reported a non-absolute path"):
        _ = engine_size.built_binary(artifact(path_text).encode())
