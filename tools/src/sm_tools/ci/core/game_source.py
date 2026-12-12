import re
lazy from collections.abc import Mapping, Sequence

from ordered.types import FrozenList, FrozenOrderedSet

GAME = "crates/game/src/"
SECTION = re.compile(r"^diff --git ", re.MULTILINE)
NEW_PATH = re.compile(r"^\+\+\+ b/(.+)$", re.MULTILINE)
HUNK = re.compile(r"^@@ [^@]*\+(\d+)(?:,\d+)? @@.*$", re.MULTILINE)

type Place = tuple[str, int]


def holds_tests(path: str) -> bool:
    return path.endswith(("/tests.rs", "_tests.rs")) or "/tests/" in path


def quoted(text: str) -> str:
    escaped = text.replace("\\", "\\\\").replace('"', '\\"')
    return f'"{escaped}"'


def rust_paths(listing: str) -> FrozenList[str]:
    return FrozenList(p for p in listing.split("\0") if p.endswith(".rs"))


def section_places(section: str) -> FrozenList[Place]:
    path = NEW_PATH.search(section)
    parts = HUNK.split(section)
    return FrozenList(
        (path.group(1), int(start) + offset)
        for start, body in zip(parts[1::2], parts[2::2], strict=True)
        for offset, _ in enumerate(
            line for line in body.splitlines() if line.startswith("+")
        )
        if path is not None
    )


def added_places(
    diff: str, new_files: Mapping[str, str]
) -> FrozenOrderedSet[Place]:
    return FrozenOrderedSet((
        *(
            place
            for part in SECTION.split(diff)
            for place in section_places(part)
        ),
        *(
            (path, line)
            for path, text in new_files.items()
            for line in range(1, len(text.splitlines()) + 1)
        ),
    ))


def report(findings: Sequence[str]) -> tuple[str, int]:
    return "".join(f"{finding}\n" for finding in findings), int(bool(findings))
