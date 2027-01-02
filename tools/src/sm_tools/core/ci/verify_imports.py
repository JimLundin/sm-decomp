import re
from pathlib import PurePosixPath
from typing import Final, NewType, final
lazy from collections.abc import Iterator
lazy from re import Match

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedSequence

ENTRY: Final = FrozenOrderedSet(
    "content",
    "ImportedContent",
    "Places",
    "rom",
    "reader",
)
ADDRESS_LOOKUPS: Final = FrozenOrderedSet(
    "world::id",
    "world::room_name",
    "world::key",
    "world::doorway",
    "world::doorway_pointer",
    "room::decode",
    "room::Door",
    "room::Room",
    "room::RoomKey",
    "dma::RomWords",
    "spritemap::load",
    "countdown::platform_tiles",
    "countdown::indirect_hdma_start",
    "flight::letter",
    "audio::resident_ceres",
)
PLACES: Final = FrozenOrderedSet(
    "intro::ListPlaces",
    "intro::Places",
    "projectile::Places",
    "projectile::ClipPlaces",
    "samus::clips::Clips",
    "samus::clips::Imported",
    "samus::clips::figure_of",
    "samus::rom_tables::records",
)
ALLOWED: Final = ENTRY | ADDRESS_LOOKUPS | PLACES
NAME: Final = r"[A-Za-z_][A-Za-z0-9_]*"
USE: Final = re.compile(r"\bimport::")
PATH: Final = re.compile(rf"((?:{NAME}::)*)(\{{[^{{}}]*\}}|{NAME})")
WHOLE: Final = re.compile(r"\buse\s+import\s*(?:;|as\b)")
UNREADABLE: Final = "a path this check can't read"
WHOLE_CRATE: Final = "the whole crate"


RustImportPath = NewType("RustImportPath", str)


@final
@record
class Finding:
    file: PurePosixPath
    line: int
    path: RustImportPath

    def text(self) -> str:
        return (
            f"{self.file}:{self.line}: import::{self.path} is not"
            " import::content or a listed address lookup"
        )


def allowed(import_path: str) -> bool:
    return any(
        import_path == entry or import_path.startswith(f"{entry}::")
        for entry in ALLOWED
    )


def members(group: str) -> Iterator[str]:
    return (
        member.strip()
        for member in group.strip("{}").split(",")
        if member.strip()
    )


def named(found: Match[str] | None) -> Iterator[str]:
    if found is None:
        return iter((UNREADABLE,))
    prefix, last = found[1], found[2]
    if last.startswith("{"):
        return (f"{prefix}{member}" for member in members(last))
    return iter((f"{prefix}{last}",))


def paths(line: str) -> FrozenList[str]:
    imports = (PATH.match(line, use.end()) for use in USE.finditer(line))
    return FrozenList(
        *(WHOLE_CRATE for _ in WHOLE.finditer(line)),
        *(path for found in imports for path in named(found)),
    )


def findings(source_name: str, *, text: str) -> OrderedSequence[Finding]:
    source = PurePosixPath(source_name)
    return FrozenList.of(
        Finding(file=source, line=number, path=RustImportPath(path))
        for number, line in enumerate(text.splitlines(), start=1)
        for path in paths(line)
        if not allowed(path)
    )
