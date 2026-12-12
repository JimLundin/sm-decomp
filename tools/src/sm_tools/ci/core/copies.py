from dataclasses import dataclass
lazy from collections.abc import Iterator, Mapping

from ordered.types import FrozenList, FrozenOrderedDict, FrozenOrderedSet

lazy from sm_tools.lane.core.prereview import Added

SHORTEST = 24
BLOCK_GAP = 3
PLAIN = FrozenOrderedSet("{}()[];, ")
VISIBILITY = FrozenList(("pub ", "pub(crate) ", "pub(super) "))
TAIL = "production behaviour comes from a clean round through the observer: ask the observer for a spec"


@dataclass(frozen=True, slots=True)
class Origin:
    path: str
    line: int
    commit: str | None


@dataclass(frozen=True, slots=True)
class Source:
    path: str
    text: str
    commit: str | None


def test_file(path: str) -> bool:
    return path.endswith(("/tests.rs", "_tests.rs")) or "/tests/" in path


def unexported(text: str) -> str:
    for prefix in VISIBILITY:
        while text.startswith(prefix):
            text = text.removeprefix(prefix)
    return text


def normal(line: str) -> str | None:
    text = " ".join(line.split())
    plain = (
        len(text.encode()) < SHORTEST
        or text.startswith(("//", "#[", "#!["))
        or unexported(text).startswith("use ")
        or all(character in PLAIN for character in text)
    )
    return None if plain else text


def keyed(source: Source) -> Iterator[tuple[str, Origin]]:
    return (
        (key, Origin(source.path, number, source.commit))
        for number, line in enumerate(source.text.splitlines(), start=1)
        if (key := normal(line)) is not None
    )


def origins(
    learned: FrozenList[Source], forgotten: Mapping[str, str]
) -> FrozenOrderedDict[str, Origin]:
    gone = FrozenOrderedSet(
        key
        for path, text in forgotten.items()
        if not test_file(path)
        for line in text.splitlines()
        if (key := normal(line)) is not None
    )
    first = FrozenOrderedDict(
        reversed(
            FrozenList(pair for source in learned for pair in keyed(source))
        )
    )
    return FrozenOrderedDict(
        (key, origin) for key, origin in first.items() if key not in gone
    )


def finding(added: Added, origin: Origin) -> str:
    owner = "import" if origin.path.startswith("crates/import") else "verify"
    at = f" at {origin.commit:.9}" if origin.commit is not None else ""
    return f"copy: {added.path}:{added.number}: this is {owner}'s code ({origin.path}:{origin.line}{at}); {TAIL}"


def findings(
    added: FrozenList[Added], known: Mapping[str, Origin]
) -> FrozenList[str]:
    matched = FrozenList(
        (line, origin)
        for line in added
        if not test_file(line.path)
        and (key := normal(line.line)) is not None
        and (origin := known.get(key)) is not None
    )
    return FrozenList(
        finding(line, origin)
        for line, origin in matched
        if any(
            other.path == line.path
            and other.number != line.number
            and abs(other.number - line.number) <= BLOCK_GAP
            for other, _ in matched
        )
    )
