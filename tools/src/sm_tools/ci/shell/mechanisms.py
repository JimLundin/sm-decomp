from pathlib import Path
from typing import Final

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from std.collections import OrderedSet

from sm_tools.ci.core.mechanisms import CRATES, LIST, findings
from sm_tools.repository.core.behaviours import SPECS, is_spec
from sm_tools.repository.core.rust import top_level_modules
from sm_tools.shell.changes import changed_paths, file_at, merge_base, run_check

CLEAN: Final = Path("crates/clean")
LIB: Final = Path("src/lib.rs")
TESTS: Final = "tests"


def declared(root: Path) -> OrderedSet[str]:
    return FrozenOrderedSet(
        f"{crate}::{name}"
        for crate in CRATES
        for name in top_level_modules(
            (root / CLEAN / crate / LIB).read_text(encoding="utf-8")
        )
        if name != TESTS
    )


def mechanisms(root: Path, base: str) -> FrozenList[str]:
    common = merge_base(root, base)
    specs = FrozenOrderedDict(
        (path, (root / path).read_text(encoding="utf-8"))
        for path in changed_paths(root, common, folder=SPECS)
        if is_spec(path)
    )
    previous = file_at(root, common, path=LIST)
    return findings(
        declared(root),
        text=(root / LIST).read_text(encoding="utf-8"),
        at_base=previous.decode() if previous is not None else None,
        specs=specs,
    )


def main() -> int:
    return run_check("mechanisms", mechanisms)
