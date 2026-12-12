import sys
from pathlib import Path
from typing import Final

import msgspec

from sm_tools.ci.core.engine_size import (
    Elf,
    Sizes,
    readelf_sections,
    readelf_symtab_functions,
    report,
    sizes,
    with_rust_names,
)
from sm_tools.shell.process import CommandError, checked, run

BUILD: Final = ("cargo", "build", "--locked", "-q", "--release", "-p", "app")
BINARY: Final = Path("target/release/super-metroid")
BASELINE: Final = Path("scenarios/engine-size.toml")
USAGE: Final = "usage: engine-size [--write]"
DEMANGLE: Final = ("c++filt", "--no-verbose", "--format=rust")


def listed(*command: str) -> str:
    return checked(command).decode("utf-8", errors="replace")


def read_elf(binary: Path) -> Elf:
    found = readelf_symtab_functions(
        listed("readelf", "--syms", "--wide", str(binary))
    )
    names = "".join(f"{item.name}\n" for item in found).encode()
    shown = checked(DEMANGLE, stdin=names).decode("utf-8", errors="replace")
    return Elf(
        file_size=binary.stat().st_size,
        sections=readelf_sections(
            listed("readelf", "--section-headers", "--wide", str(binary))
        ),
        functions=with_rust_names(found, shown=shown.splitlines()),
    )


def recorded(baseline: Path, *, current: Sizes, write: bool) -> Sizes:
    if write:
        _ = baseline.write_bytes(msgspec.toml.encode(current))
        return current
    return msgspec.toml.decode(baseline.read_bytes(), type=Sizes)


def engine_report(binary: Path, *, baseline: Path, write: bool) -> str:
    elf = read_elf(binary)
    return report(recorded(baseline, current=sizes(elf), write=write), elf=elf)


def build_report(*, write: bool) -> int:
    return run(BUILD, capture_stderr=False).status or printed(write=write)


def printed(*, write: bool) -> int:
    try:
        print(engine_report(BINARY, baseline=BASELINE, write=write), end="")
    except (OSError, ValueError, CommandError, msgspec.MsgspecError) as error:
        print(f"engine-size: {error}", file=sys.stderr)
        return 1
    return 0


def main() -> int:
    match sys.argv[1:]:
        case []:
            return build_report(write=False)
        case ["--write"]:
            return build_report(write=True)
        case _:
            print(USAGE, file=sys.stderr)
            return 2
