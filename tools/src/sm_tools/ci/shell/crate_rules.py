import sys
from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Err, catching

from sm_tools.ci.core.crate_rules import (
    LEDGER,
    Finding,
    inventory_findings,
    source_findings,
)
from sm_tools.repository.shell.cargo_graph import read_graph
from sm_tools.repository.shell.inventory import cargo_metadata
from sm_tools.shell.decoding import decoded, toml_bytes
from sm_tools.shell.sources import rust_sources


class InventoryError(ValueError):
    pass


def dependencies(data: bytes) -> FrozenOrderedDict[str, FrozenOrderedSet[str]]:
    rows = decoded(
        toml_bytes(data, schema=dict[str, list[str]]),
        LEDGER,
        refusal=InventoryError,
    )
    table = FrozenOrderedDict(
        (name, FrozenOrderedSet(deps)) for name, deps in rows.items()
    )
    for name, deps in rows.items():
        if len(deps) != len(table[name]):
            message = f"{LEDGER}: {name} lists a dependency twice"
            raise InventoryError(message)
    return table


@catching(OSError, ValueError)
def collect_inventory(root: Path) -> FrozenList[Finding]:
    return inventory_findings(
        read_graph(cargo_metadata(root, "--locked", "--all-features")),
        table=dependencies((root / LEDGER).read_bytes()),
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
