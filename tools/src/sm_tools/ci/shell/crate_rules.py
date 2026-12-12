import sys
from pathlib import Path

from ordered.types import FrozenOrderedDict

from sm_tools.ci.core.crate_rules import inventory_findings, source_findings
from sm_tools.repository.core.cargo_graph import read_graph
from sm_tools.repository.shell.inventory import output

README = Path("crates/README.md")
METADATA = (
    "cargo",
    "metadata",
    "--locked",
    "--all-features",
    "--format-version",
    "1",
)
FILES = ("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard")


def main() -> int:
    root = Path()
    listed = output((*FILES, "--", "crates/*.rs"), root).split("\0")
    texts = FrozenOrderedDict(
        (name, (root / name).read_text(encoding="utf-8"))
        for name in sorted(listed)
        if name and (root / name).is_file()
    )
    try:
        inventory = inventory_findings(
            read_graph(output(METADATA, root)),
            README.read_text(encoding="utf-8"),
        )
    except ValueError as error:
        _ = sys.stderr.write(f"crate-rules: {error}\n")
        return 2
    found = (*inventory, *source_findings(texts))
    _ = sys.stdout.write("".join(f"{finding.text()}\n" for finding in found))
    _ = sys.stdout.write(f"crate-rules: {len(found)} findings\n")
    return 1 if found else 0
