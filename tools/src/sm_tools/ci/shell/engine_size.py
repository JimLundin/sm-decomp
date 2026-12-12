import sys
from pathlib import Path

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

BUILD = ("cargo", "build", "--locked", "-q", "--release", "-p", "app")
BINARY = Path("target/release/super-metroid")
BASELINE = Path("scenarios/engine-size.toml")
USAGE = "usage: engine-size [--write]"
DEMANGLE = ("c++filt", "--no-verbose", "--format=rust")


def listed(*command: str) -> str:
    return checked(command).decode("utf-8", errors="replace")


def read_elf(binary: Path) -> Elf:
    found = readelf_symtab_functions(
        listed("readelf", "--syms", "--wide", str(binary))
    )
    names = "".join(f"{item.name}\n" for item in found).encode()
    shown = checked(DEMANGLE, stdin=names).decode("utf-8", errors="replace")
    return Elf(
        binary.stat().st_size,
        readelf_sections(
            listed("readelf", "--section-headers", "--wide", str(binary))
        ),
        with_rust_names(found, shown.splitlines()),
    )


def recorded(baseline: Path, current: Sizes, *, write: bool) -> Sizes:
    try:
        if write:
            _ = baseline.write_bytes(msgspec.toml.encode(current))
            return current
        return msgspec.toml.decode(baseline.read_bytes(), type=Sizes)
    except msgspec.MsgspecError as error:
        message = f"{baseline}: {error}"
        raise ValueError(message) from error


def engine_report(binary: Path, baseline: Path, *, write: bool) -> str:
    elf = read_elf(binary)
    return report(recorded(baseline, sizes(elf), write=write), elf)


def build_report(*, write: bool) -> int:
    return run(BUILD, capture_stderr=False).status or printed(write=write)


def printed(*, write: bool) -> int:
    try:
        _ = sys.stdout.write(engine_report(BINARY, BASELINE, write=write))
    except (OSError, ValueError, CommandError, msgspec.MsgspecError) as error:
        _ = sys.stderr.write(f"engine-size: {error}\n")
        return 1
    return 0


def main() -> int:
    match sys.argv[1:]:
        case []:
            return build_report(write=False)
        case ["--write"]:
            return build_report(write=True)
        case _:
            _ = sys.stderr.write(f"{USAGE}\n")
            return 2
