import sys
from pathlib import Path
from typing import Final

from std.collections import FrozenList
from std.result import Err, catching
lazy from std.result import Result

from sm_tools.ci.core.crate_rules import (
    Finding,
    inventory_findings,
    source_findings,
)
from sm_tools.repository.shell.cargo_graph import read_graph
from sm_tools.repository.shell.inventory import cargo_metadata
from sm_tools.shell.sources import rust_sources

README: Final = Path("crates/README.md")


@catching(ValueError)
def collect_inventory(root: Path) -> Result[FrozenList[Finding], str]:
    return inventory_findings(
        read_graph(cargo_metadata(root, "--locked", "--all-features")),
        readme=README.read_text(encoding="utf-8"),
    )


def main() -> int:
    root = Path()
    texts = rust_sources(root, ("crates",))
    inventory = collect_inventory(root)
    if isinstance(inventory, Err):
        _ = sys.stderr.write(f"crate-rules: {inventory.error}\n")
        return 2
    found = (*inventory.value, *source_findings(texts))
    _ = sys.stdout.write("".join(f"{finding.text()}\n" for finding in found))
    _ = sys.stdout.write(f"crate-rules: {len(found)} findings\n")
    return 1 if found else 0
