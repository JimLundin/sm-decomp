from pathlib import Path
from typing import Final

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from std.collections import OrderedSet

from sm_tools.core.ci.mechanisms import CRATES, LIST, findings
from sm_tools.core.repository.behaviours import SPECS, is_spec
from sm_tools.core.repository.rust import top_level_modules
from sm_tools.shell.application.io import read_text
from sm_tools.shell.interfaces.changes import (
    changed_paths,
    file_at,
    merge_base,
    run_check,
)

CLEAN: Final = Path("crates/clean")
LIB: Final = Path("src/lib.rs")
TESTS: Final = "tests"


def declared(root: Path) -> OrderedSet[str]:
    return FrozenOrderedSet.of(
        f"{crate}::{name}"
        for crate in CRATES
        for name in top_level_modules(read_text(root / CLEAN / crate / LIB))
        if name != TESTS
    )


def mechanisms(root: Path, base: str) -> FrozenList[str]:
    common = merge_base(root, base)
    specs = FrozenOrderedDict.of_pairs(
        (path, read_text(root / path))
        for path in changed_paths(root, common, folder=SPECS)
        if is_spec(path)
    )
    previous = file_at(root, common, git_name=LIST)
    return findings(
        declared(root),
        text=read_text(root / LIST),
        at_base=previous.decode() if previous is not None else None,
        specs=specs,
    )


def main() -> int:
    return run_check("mechanisms", mechanisms)
