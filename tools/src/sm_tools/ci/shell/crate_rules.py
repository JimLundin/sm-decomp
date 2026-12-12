import sys
from functools import partial
from pathlib import Path
from typing import Final

from std.result import Ok

from sm_tools.ci.core.crate_rules import inventory_findings, source_findings
from sm_tools.repository.core.cargo_graph import read_graph
from sm_tools.repository.shell.inventory import output
from sm_tools.shell.sources import rust_sources

README: Final = Path("crates/README.md")
METADATA: Final = (
    "cargo",
    "metadata",
    "--locked",
    "--all-features",
    "--format-version",
    "1",
)


def main() -> int:
    root = Path()
    texts = rust_sources(root, folders=("crates",))
    try:
        graph = read_graph(output(METADATA, root=root))
        readme = README.read_text(encoding="utf-8")
    except ValueError as error:
        _ = sys.stderr.write(f"crate-rules: {error}\n")
        return 2
    match graph >> partial(inventory_findings, readme=readme):
        case Ok(inventory):
            pass
        case failed:
            _ = sys.stderr.write(f"crate-rules: {failed.error}\n")
            return 2
    found = (*inventory, *source_findings(texts))
    _ = sys.stdout.write("".join(f"{finding.text()}\n" for finding in found))
    _ = sys.stdout.write(f"crate-rules: {len(found)} findings\n")
    return 1 if found else 0
