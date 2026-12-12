lazy from pathlib import Path

from ordered.types import FrozenList

from sm_tools.ci.core.copies import Source, findings, origins
from sm_tools.shell import changes

GAME = "crates/game"
ORIGINAL = FrozenList(("crates/verify", "crates/import"))


def current(root: Path, folder: str) -> FrozenList[Source]:
    return FrozenList(
        Source(file.relative_to(root).as_posix(), file.read_text("utf-8"), None)
        for file in sorted((root / folder).rglob(f"*{changes.RUST}"))
        if file.is_file()
    )


def copies(root: Path, base: str) -> FrozenList[str]:
    base = changes.merge_base(root, base)
    added = changes.added(root, base, (GAME,))
    if not added:
        return FrozenList()
    learned = FrozenList((
        *(source for folder in ORIGINAL for source in current(root, folder)),
        *(
            Source(path, text, base)
            for path, text in changes.files_at(root, base, ORIGINAL).items()
        ),
    ))
    game = changes.files_at(root, base, (GAME,))
    return findings(added, origins(learned, game))


def main() -> int:
    return changes.run_check("copies", copies)
