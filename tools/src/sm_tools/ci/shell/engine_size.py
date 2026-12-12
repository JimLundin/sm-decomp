import sys
from pathlib import Path

import msgspec

from sm_tools.ci.core.engine_size import Sizes, parse, report, sizes
from sm_tools.shell.process import run

BUILD = ("cargo", "build", "--locked", "-q", "--release", "-p", "app")
BINARY = Path("target/release/super-metroid")
BASELINE = Path("scenarios/engine-size.toml")
USAGE = "usage: engine-size [--write]"


def recorded(baseline: Path, current: Sizes, *, write: bool) -> Sizes:
    if write:
        _ = baseline.write_bytes(msgspec.toml.encode(current))
        return current
    return msgspec.toml.decode(baseline.read_bytes(), type=Sizes)


def engine_report(binary: Path, baseline: Path, *, write: bool) -> str:
    elf = parse(binary.read_bytes())
    return report(recorded(baseline, sizes(elf), write=write), elf)


def build_report(*, write: bool) -> int:
    return run(BUILD, capture_stderr=False).status or printed(write=write)


def printed(*, write: bool) -> int:
    try:
        print(engine_report(BINARY, BASELINE, write=write), end="")
    except (OSError, ValueError, msgspec.MsgspecError) as error:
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
