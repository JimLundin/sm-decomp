from functools import reduce
from pathlib import PurePosixPath
from typing import Final, final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import (
    OrderedMapping,
    OrderedSequence,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.repository.core.rust import holds_tests
lazy from sm_tools.lane.core.prereview import Added

SHORTEST: Final = 24
BLOCK_GAP: Final = 3
PLAIN: Final = FrozenOrderedSet("{}()[];, ")
VISIBILITY: Final = FrozenList(("pub ", "pub(crate) ", "pub(super) "))
TAIL: Final = "production behaviour comes from a clean round through the observer: ask the observer for a spec"


@final
@record
class Origin:
    path: PurePosixPath
    line: int
    commit: str | None


@final
@record
class Source:
    path: PurePosixPath
    text: str
    commit: str | None


def _without(text: str, prefix: str) -> str:
    if not text.startswith(prefix):
        return text
    return _without(text.removeprefix(prefix), prefix=prefix)


def unexported(text: str) -> str:
    return reduce(_without, VISIBILITY, text)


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
        (key, Origin(path=source.path, line=number, commit=source.commit))
        for number, line in enumerate(source.text.splitlines(), start=1)
        if (key := normal(line)) is not None
    )


def origins(
    learned: ReadableSequence[Source], *, forgotten: ReadableMapping[str, str]
) -> OrderedMapping[str, Origin]:
    gone = FrozenOrderedSet(
        key
        for path, text in forgotten.items()
        if not holds_tests(path)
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


def finding(added: Added, *, origin: Origin) -> str:
    owner = (
        "import" if origin.path.parts[:2] == ("crates", "import") else "verify"
    )
    at = f" at {origin.commit:.9}" if origin.commit is not None else ""
    return f"copy: {added.path}:{added.number}: this is {owner}'s code ({origin.path}:{origin.line}{at}); {TAIL}"


def _origin(
    line: Added, *, known: ReadableMapping[str, Origin]
) -> Origin | None:
    if holds_tests(str(line.path)):
        return None
    key = normal(line.line)
    return known.get(key) if key is not None else None


def findings(
    added: ReadableSequence[Added], *, known: ReadableMapping[str, Origin]
) -> OrderedSequence[str]:
    matched = FrozenList(
        (line, origin)
        for line in added
        if (origin := _origin(line, known=known)) is not None
    )
    return FrozenList(
        finding(line, origin=origin)
        for line, origin in matched
        if any(
            other.path == line.path
            and other.number != line.number
            and abs(other.number - line.number) <= BLOCK_GAP
            for other, _ in matched
        )
    )
