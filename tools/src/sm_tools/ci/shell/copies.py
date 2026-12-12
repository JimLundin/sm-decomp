from typing import Final
lazy from pathlib import Path

from std.collections import FrozenList

from sm_tools.ci.core.copies import Source, findings, origins
from sm_tools.shell import changes
from sm_tools.shell.sources import rust_sources

GAME: Final = "crates/game"
ORIGINAL: Final = FrozenList(("crates/verify", "crates/import"))


def copies(root: Path, base: str) -> FrozenList[str]:
    base = changes.merge_base(root, base)
    added = changes.added(root, base, (GAME,))
    if not added:
        return FrozenList()
    learned = FrozenList((
        *(
            Source(path, text, None)
            for folder in ORIGINAL
            for path, text in rust_sources(root, (folder,)).items()
        ),
        *(
            Source(path, text, base)
            for path, text in changes.files_at(root, base, ORIGINAL).items()
        ),
    ))
    game = changes.files_at(root, base, (GAME,))
    return findings(added, origins(learned, game))


def main() -> int:
    return changes.run_check("copies", copies)
