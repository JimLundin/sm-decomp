import re
from dataclasses import dataclass

from std.collections import FrozenList, FrozenOrderedSet

ENTRY = FrozenOrderedSet(("content", "Places", "rom", "reader"))
ADDRESS_LOOKUPS = FrozenOrderedSet((
    "world::id",
    "world::key",
    "world::doorway",
    "world::doorway_pointer",
    "room::decode",
    "room::Door",
    "spritemap::load",
    "countdown::platform_tiles",
    "countdown::indirect_hdma_start",
    "flight::letter",
    "audio::resident_ceres",
))
PLACES = FrozenOrderedSet((
    "intro::ListPlaces",
    "intro::Places",
    "projectile::Places",
    "samus::clips::Clips",
    "samus::clips::Imported",
    "samus::clips::figure_of",
    "samus::rom_tables::records",
))
ALLOWED = ENTRY | ADDRESS_LOOKUPS | PLACES
NAME = r"[A-Za-z_][A-Za-z0-9_]*"
USE = re.compile(r"\bimport::")
PATH = re.compile(rf"((?:{NAME}::)*)(\{{[^{{}}]*\}}|{NAME})")
WHOLE = re.compile(r"\buse\s+import\s*(?:;|as\b)")
UNREADABLE = "a path this check can't read"
WHOLE_CRATE = "the whole crate"


@dataclass(frozen=True, slots=True)
class Finding:
    file: str
    line: int
    path: str

    def text(self) -> str:
        return (
            f"{self.file}:{self.line}: import::{self.path} is not"
            " import::content or a listed address lookup"
        )


def allowed(path: str) -> bool:
    return any(
        path == entry or path.startswith(f"{entry}::") for entry in ALLOWED
    )


def members(group: str) -> FrozenList[str]:
    return FrozenList(
        member.strip()
        for member in group.strip("{}").split(",")
        if member.strip()
    )


def named(found: re.Match[str] | None) -> FrozenList[str]:
    if found is None:
        return FrozenList((UNREADABLE,))
    prefix, last = found[1], found[2]
    if last.startswith("{"):
        return FrozenList(f"{prefix}{member}" for member in members(last))
    return FrozenList((f"{prefix}{last}",))


def paths(line: str) -> FrozenList[str]:
    return FrozenList((
        *(WHOLE_CRATE for _ in WHOLE.finditer(line)),
        *(
            path
            for use in USE.finditer(line)
            for path in named(PATH.match(line, use.end()))
        ),
    ))


def findings(file: str, text: str) -> FrozenList[Finding]:
    return FrozenList(
        Finding(file, number, path)
        for number, line in enumerate(text.splitlines(), start=1)
        for path in paths(line)
        if not allowed(path)
    )
