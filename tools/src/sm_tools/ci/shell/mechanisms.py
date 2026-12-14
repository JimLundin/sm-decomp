from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.core.mechanisms import CRATES, LIST, SPECS, findings, is_spec
from sm_tools.repository.core.rust import top_level_modules
from sm_tools.shell import changes

CLEAN = Path("crates/clean")
LIB = Path("src/lib.rs")
TESTS = "tests"


def declared(root: Path) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        f"{crate}::{name}"
        for crate in CRATES
        for name in top_level_modules(
            (root / CLEAN / crate / LIB).read_text(encoding="utf-8")
        )
        if name != TESTS
    )


def mechanisms(root: Path, base: str) -> FrozenList[str]:
    base = changes.merge_base(root, base)
    specs = FrozenOrderedDict(
        (path, (root / path).read_text(encoding="utf-8"))
        for path in changes.changed_paths(root, base, SPECS)
        if is_spec(path)
    )
    previous = changes.file_at(root, base, LIST)
    return findings(
        declared(root),
        (root / LIST).read_text(encoding="utf-8"),
        previous.decode() if previous is not None else None,
        specs,
    )


def main() -> int:
    return changes.run_check("mechanisms", mechanisms)
