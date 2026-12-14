from typing import Final
lazy from pathlib import Path

from std.collections import FrozenList

from sm_tools.ci.core.copies import Source, findings, origins
from sm_tools.shell import changes
from sm_tools.shell.changes import files_at, merge_base, run_check
from sm_tools.shell.sources import rust_sources

GAME: Final = "crates/game"
ORIGINAL: Final = FrozenList(("crates/verify", "crates/import"))


def copies(root: Path, base: str) -> FrozenList[str]:
    merged = merge_base(root, base=base)
    added = changes.added(root, base=merged, folders=(GAME,))
    if not added:
        return FrozenList()
    learned = FrozenList((
        *(
            Source(path=path, text=text, commit=None)
            for folder in ORIGINAL
            for path, text in rust_sources(root, folders=(folder,)).items()
        ),
        *(
            Source(path=path, text=text, commit=merged)
            for path, text in files_at(
                root, commit=merged, folders=ORIGINAL
            ).items()
        ),
    ))
    game = files_at(root, commit=merged, folders=(GAME,))
    return findings(added, known=origins(learned, forgotten=game))


def main() -> int:
    return run_check("copies", check=copies)
