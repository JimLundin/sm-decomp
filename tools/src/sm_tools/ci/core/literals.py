from collections import Counter
from dataclasses import dataclass
from itertools import groupby
from re import compile
from typing import Final, final
lazy from collections.abc import Mapping, Sequence

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    tally,
)
from std.record import record

from sm_tools.ci.core.game_source import GAME, Place, quoted
from sm_tools.repository.core import rust
from sm_tools.repository.core.rust import holds_tests, production_leaves

USAGE: Final = "usage: literals BASE|--write\n"
LEDGER: Final = "tools/ledgers/literals.toml"
HEADER: Final = (
    "# Game's numeric literals outside exact, state and tests, by file, item"
    " and spelling.\n# `literals --write` rewrites it from the working tree.\n"
)
NUMBERS: Final = FrozenOrderedSet(("integer_literal", "float_literal"))
UNCOUNTED: Final = FrozenOrderedSet(("exact", "exact.rs", "state", "state.rs"))
ZERO_OR_ONE: Final = compile(r"[01]_*(?:[ui].*)?")
MOVE: Final = "move the value into the clean model's Rules or data through an observer round"
REWRITE: Final = "`literals --write` rewrites the ledger"

type Ledger = Mapping[str, Mapping[str, Mapping[str, int]]]


@final
@dataclass(frozen=True, slots=True, order=True)
class Key:
    path: str
    item: str
    spelling: str


@final
@record
class Sighting:
    key: Key
    line: int


type Counts = Mapping[Key, int]
type Row = tuple[Key, int]


def covered(path: str) -> bool:
    top, *_ = path.removeprefix(GAME).split("/")
    return (
        path.startswith(GAME) and top not in UNCOUNTED and not holds_tests(path)
    )


def counted(source: bytes, leaf: rust.Leaf) -> bool:
    before = source[: leaf.span.start]
    tuple_index = before.endswith(b".") and not before.endswith(b"..")
    return (
        leaf.kind in NUMBERS
        and not tuple_index
        and not ZERO_OR_ONE.fullmatch(leaf.text)
    )


def literals(path: str, text: str) -> FrozenList[Sighting]:
    source = text.encode()
    return FrozenList(
        Sighting(key=Key(path, leaf.item, leaf.text), line=leaf.line)
        for leaf in production_leaves(source)
        if counted(source, leaf)
    )


def sightings(files: Mapping[str, str]) -> FrozenList[Sighting]:
    return FrozenList(
        sighting
        for path, text in files.items()
        if covered(path)
        for sighting in literals(path, text)
    )


def counts(found: Sequence[Sighting]) -> FrozenOrderedDict[Key, int]:
    return tally(sighting.key for sighting in found)


def flat(ledger: Ledger) -> FrozenOrderedDict[Key, int]:
    return FrozenOrderedDict(
        (Key(path, item, spelling), count)
        for path, items in ledger.items()
        for item, spellings in items.items()
        for spelling, count in spellings.items()
    )


def path_of(row: Row) -> str:
    key, _ = row
    return key.path


def item_of(row: Row) -> str:
    key, _ = row
    return key.item


def item_row(item: str, rows: Sequence[Row]) -> str:
    spelt = ", ".join(f"{quoted(key.spelling)} = {n}" for key, n in rows)
    return f"{quoted(item)} = {{ {spelt} }}\n"


def path_section(path: str, rows: Sequence[Row]) -> str:
    return f"\n[{quoted(path)}]\n" + "".join(
        item_row(item, FrozenList(group))
        for item, group in groupby(rows, key=item_of)
    )


def written(counted: Counts) -> str:
    return HEADER + "".join(
        path_section(path, FrozenList(group))
        for path, group in groupby(sorted(counted.items()), key=path_of)
    )


def above(
    key: Key,
    found: Sequence[Sighting],
    *,
    limit: int,
    added: FrozenOrderedSet[Place],
) -> FrozenList[str]:
    path, item, spelling = key.path, key.item, key.spelling
    held = FrozenList(seen.line for seen in found if seen.key == key)
    new = FrozenList(line for line in held if (path, line) in added)
    if new:
        return FrozenList(
            f"literal: {path}:{line}: `{spelling}` in `{item}` is new behaviour: {MOVE}. If the line only moved, {REWRITE}"
            for line in new
        )
    return FrozenList((
        f"literal ledger: {path}: `{item}` holds {len(held)} `{spelling}` and the ledger lists {limit}: {REWRITE}",
    ))


def totals(counted: Counts) -> Counter[str]:
    return sum(
        (Counter({key.spelling: n}) for key, n in counted.items()),
        Counter[str](),
    )


def findings(
    found: Sequence[Sighting],
    added: FrozenOrderedSet[Place],
    *,
    listed: Counts,
    at_base: Counts,
) -> FrozenList[str]:
    held = counts(found)
    before = totals(at_base)
    return FrozenList((
        *(
            finding
            for key, count in sorted(held.items())
            if count > listed.get(key, 0)
            for finding in above(
                key, found, limit=listed.get(key, 0), added=added
            )
        ),
        *(
            f"literal ledger: {key.path}: `{key.item}` holds {held.get(key, 0)} `{key.spelling}` and the ledger lists {count}: lower it; {REWRITE}"
            for key, count in sorted(listed.items())
            if count > held.get(key, 0)
        ),
        *(
            f"literal ledger: lists `{spelling}` {count} times, {before.get(spelling, 0)} at the base: the ledger only shrinks; {MOVE}"
            for spelling, count in sorted(totals(listed).items())
            if count > before.get(spelling, 0)
        ),
    ))
