import sys
from pathlib import Path, PurePosixPath
from typing import Final
lazy from collections.abc import Iterator

from checks.languages.judging import texts
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Err, catching
from std.schema import FrozenTomlValue
lazy from std.collections import OrderedMapping, ReadableMapping

from sm_tools.ci.core import named_cases
from sm_tools.ci.core.crate_rules import (
    LEDGER,
    Finding,
    inventory_findings,
    source_findings,
)
from sm_tools.repository.shell.cargo_graph import read_graph
from sm_tools.repository.shell.inventory import cargo_metadata
from sm_tools.shell.decoding import decoded, toml_bytes
from sm_tools.shell.process import output
from sm_tools.shell.sources import LISTED, rust_sources

FIXTURES: Final = (
    "scenarios/replay/*.toml",
    "scenarios/vectors/*.toml",
    "crates/verify/src/*.toml",
)


def fixture_sources(root: Path) -> OrderedMapping[str, str]:
    listed = output("git", *LISTED, *FIXTURES, cwd=root, check=True)
    return texts(str(root), paths=listed.stdout.decode().split("\0"))


def fixture_findings(fixtures: ReadableMapping[str, str]) -> Iterator[Finding]:
    for file, text in fixtures.items():
        if "true" not in text and "false" not in text:
            continue
        match toml_bytes(text, schema=FrozenOrderedDict[str, FrozenTomlValue]):
            case Err(error):
                yield Finding(
                    path=PurePosixPath(file),
                    line=0,
                    rule=named_cases.RULE,
                    detail=error.message,
                )
            case parsed:
                for key in named_cases.boolean_values(parsed.value):
                    yield Finding(
                        path=PurePosixPath(file),
                        line=0,
                        rule=named_cases.RULE,
                        detail=f"{key}: use a named case in the fixture",
                    )


def dependencies(data: bytes) -> OrderedMapping[str, FrozenOrderedSet[str]]:
    rows = decoded(
        toml_bytes(data, schema=dict[str, list[str]]),
        LEDGER,
    )
    for name, deps in rows.items():
        if len(deps) != len(FrozenOrderedSet(deps)):
            message = f"{LEDGER}: {name} lists a dependency twice"
            raise ValueError(message)
    return FrozenOrderedDict(
        (name, FrozenOrderedSet(deps)) for name, deps in rows.items()
    )


@catching(OSError, ValueError)
def collect_inventory(root: Path) -> FrozenList[Finding]:
    return inventory_findings(
        read_graph(cargo_metadata(root, "--locked", "--all-features")),
        table=dependencies((root / LEDGER).read_bytes()),
    )


def main() -> int:
    root = Path()
    sources = rust_sources(root, ("crates",))
    inventory = collect_inventory(root)
    if isinstance(inventory, Err):
        _ = sys.stderr.write(f"crate-rules: {inventory.error}\n")
        return 2
    found = (
        *inventory.value,
        *source_findings(sources),
        *fixture_findings(fixture_sources(root)),
    )
    _ = sys.stdout.write("".join(f"{finding.text()}\n" for finding in found))
    _ = sys.stdout.write(f"crate-rules: {len(found)} findings\n")
    return 1 if found else 0
