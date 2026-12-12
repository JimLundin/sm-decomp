from typing import Final

from sm_tools.ci.core.verify_imports import findings
from sm_tools.shell.checkout import ROOT

VERIFY: Final = "crates/verify"


def main() -> int:
    found = tuple(
        finding
        for path in sorted((ROOT / VERIFY).rglob("*.rs"))
        for finding in findings(
            path.relative_to(ROOT).as_posix(), path.read_text(encoding="utf-8")
        )
    )
    for finding in found:
        print(finding.text())
    print(f"verify-imports: {len(found)} importer paths outside the list")
    return 1 if found else 0
