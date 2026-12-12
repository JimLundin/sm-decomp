from pathlib import Path
from typing import Final

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.core.mechanisms import CRATES, LIST, SPECS, findings, is_spec
from sm_tools.repository.core.rust import top_level_modules
from sm_tools.shell import changes

CLEAN: Final = Path("crates/clean")
LIB: Final = Path("src/lib.rs")
TESTS: Final = "tests"


def declared(root: Path) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        f"{crate}::{name}"
        for crate in CRATES
        for name in top_level_modules(
            (root / CLEAN / crate / LIB).read_text(encoding="utf-8")
        )
        if name != TESTS
    )


def mechanisms(root: Path, *, base: str) -> FrozenList[str]:
    merged = changes.merge_base(root, base=base)
    specs = FrozenOrderedDict(
        (path, (root / path).read_text(encoding="utf-8"))
        for path in changes.changed_paths(root, base=merged, folder=SPECS)
        if is_spec(path)
    )
    return findings(
        declared(root),
        text=(root / LIST).read_text(encoding="utf-8"),
        at_base=changes.file_at(root, commit=merged, path=LIST),
        specs=specs,
    )


def main() -> int:
    return changes.run_check("mechanisms", check=mechanisms)
