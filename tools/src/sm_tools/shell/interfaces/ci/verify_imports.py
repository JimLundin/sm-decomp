import sys
from typing import Final

from std.collections import FrozenList

from sm_tools.core.ci.verify_imports import findings
from sm_tools.shell.application.checkout import ROOT

VERIFY: Final = "crates/verify"


def main() -> int:
    found = FrozenList.of(
        finding
        for path in sorted((ROOT / VERIFY).rglob("*.rs"))
        for finding in findings(
            path.relative_to(ROOT).as_posix(),
            text=path.read_text(encoding="utf-8"),
        )
    )
    _ = sys.stdout.writelines(f"{finding.text()}\n" for finding in found)
    _ = sys.stdout.write(
        f"verify-imports: {len(found)} importer paths outside the list\n"
    )
    return 1 if found else 0
