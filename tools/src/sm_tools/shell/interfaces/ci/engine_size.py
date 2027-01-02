import sys
from pathlib import Path
from subprocess import CalledProcessError
from typing import Final, NotRequired, TypedDict
lazy from collections.abc import Iterator

from std.codec import JsonValue
from std.collections import FrozenList
from std.files import file_size
from std.result import Err, catching, raised
from std.runtime import run

from sm_tools.core.ci.engine_size import (
    Elf,
    Sizes,
    readelf_sections,
    readelf_symtab_functions,
    report,
    sizes,
    with_rust_names,
)
from sm_tools.shell.application.decoding import decoded, json_bytes, toml_bytes
from sm_tools.shell.application.io import file_task, read_bytes
from sm_tools.shell.application.process import output

BUILD: Final = (
    "cargo",
    "build",
    "--locked",
    "-q",
    "--release",
    "-p",
    "app",
    "--message-format=json-render-diagnostics",
)
BINARY_NAME: Final = "super-metroid"
BASELINE: Final = Path("scenarios/engine-size.toml")
USAGE: Final = "usage: engine-size [--write]"
DEMANGLE: Final = ("c++filt", "--no-verbose", "--format=rust")


class CargoTarget(TypedDict, extra_items=JsonValue):
    name: str
    kind: FrozenList[str]


class CargoMessage(TypedDict, extra_items=JsonValue):
    reason: str
    target: NotRequired[CargoTarget]
    executable: NotRequired[str | None]


def cargo_executables(cargo_stdout: bytes) -> Iterator[Path]:
    for line in cargo_stdout.splitlines():
        if not line.startswith(b"{"):
            continue
        match decoded(json_bytes(line, CargoMessage), "Cargo build"):
            case {
                "reason": "compiler-artifact",
                "target": {"name": name, "kind": ["bin"]},
                "executable": str() as path,
            } if name == BINARY_NAME:
                binary = Path(path)
                if not binary.is_absolute():
                    message = (
                        f"Cargo reported a non-absolute path for {BINARY_NAME}"
                    )
                    raise ValueError(message)
                yield binary
            case _:
                pass


def built_binary(cargo_stdout: bytes) -> Path:
    match executables := FrozenList.of(cargo_executables(cargo_stdout)):
        case [binary]:
            return binary
        case _:
            message = f"Cargo reported {len(executables)} executables for {BINARY_NAME}"
            raise ValueError(message)


def listed(table_option: str, binary: Path) -> str:
    table = output("readelf", table_option, "--wide", str(binary), check=True)
    return table.stdout.decode("utf-8", errors="replace")


def read_elf(binary: Path) -> Elf:
    found = readelf_symtab_functions(listed("--syms", binary))
    names = "".join(f"{item.name}\n" for item in found).encode()
    demangled = output(*DEMANGLE, stdin=names, check=True)
    shown = demangled.stdout.decode("utf-8", errors="replace")
    listing = listed("--section-headers", binary)
    symbols = FrozenList.of(shown.splitlines())
    return Elf(
        file_size=raised(binary >> file_size > run(core_limit=1)),
        sections=FrozenList.of(readelf_sections(listing)),
        functions=with_rust_names(found, symbols),
    )


def recorded(baseline: Path, current: Sizes, *, write: bool) -> Sizes:
    if write:
        _ = file_task(baseline.write_text, current.toml(), encoding="utf-8")
        return current
    found = toml_bytes(read_bytes(baseline), schema=Sizes)
    return decoded(found, str(baseline))


def engine_report(binary: Path, baseline: Path, *, write: bool) -> str:
    elf = read_elf(binary)
    measured = sizes(elf)
    return report(recorded(baseline, measured, write=write), elf)


def build_report(*, write: bool) -> int:
    built = output(*BUILD, capture_stderr=False)
    return built.returncode or printed(built.stdout, write=write)


@catching(OSError, ValueError, CalledProcessError)
def write_report(cargo_stdout: bytes, *, write: bool) -> None:
    binary = built_binary(cargo_stdout)
    _ = sys.stdout.write(engine_report(binary, BASELINE, write=write))


def printed(cargo_stdout: bytes, *, write: bool) -> int:
    match result := write_report(cargo_stdout, write=write):
        case Err():
            _ = sys.stderr.write(f"engine-size: {result.error}\n")
            return 1
        case _:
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
