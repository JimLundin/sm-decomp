from pathlib import PurePosixPath
from typing import Final
lazy from pathlib import Path

from std.collections import FrozenList
lazy from std.collections import OrderedSequence

from sm_tools.core.ci.copies import Source, findings, origins
from sm_tools.shell.interfaces import changes
from sm_tools.shell.interfaces.changes import files_at, merge_base, run_check
from sm_tools.shell.interfaces.sources import rust_sources

GAME: Final = "crates/game"
ORIGINAL: Final = FrozenList("crates/verify", "crates/import")


def copies(root: Path, base: str) -> OrderedSequence[str]:
    merged = merge_base(root, base=base)
    added = changes.added(
        root,
        base=merged,
        folders=FrozenList(GAME),
    )
    added_lines = FrozenList.of(added)
    if not added_lines:
        return FrozenList()
    learned = FrozenList(
        *(
            Source(path=PurePosixPath(path), text=text, commit=None)
            for folder in ORIGINAL
            for path, text in rust_sources(
                root,
                folders=FrozenList(folder),
            ).items()
        ),
        *(
            Source(path=PurePosixPath(path), text=text, commit=merged)
            for path, text in files_at(
                root, commit=merged, folders=ORIGINAL
            ).items()
        ),
    )
    game = files_at(
        root,
        commit=merged,
        folders=FrozenList(GAME),
    )
    return findings(added_lines, known=origins(learned, forgotten=game))


def main() -> int:
    return run_check("copies", check=copies)
