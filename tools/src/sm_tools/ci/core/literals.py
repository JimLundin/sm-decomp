import re
from collections import Counter
from itertools import groupby
from typing import Final, NamedTuple, final
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedSet

from sm_tools.ci.core.game_source import GAME, Place, quoted
from sm_tools.repository.core import rust
from sm_tools.repository.core.rust import holds_tests

USAGE: Final = "usage: literals BASE|--write\n"
LEDGER: Final = "tools/ledgers/literals.toml"
HEADER: Final = (
    "# Game's numeric literals outside exact, state and tests, by file, item"
    " and spelling.\n# `literals --write` rewrites it from the working tree.\n"
)
NUMBERS: Final = FrozenOrderedSet(("integer_literal", "float_literal"))
UNCOUNTED: Final = FrozenOrderedSet(("exact", "exact.rs", "state", "state.rs"))
ZERO_OR_ONE: Final = re.compile(r"[01]_*(?:[ui].*)?")
MOVE: Final = "move the value into the clean model's Rules or data through an observer round"
REWRITE: Final = "`literals --write` rewrites the ledger"

type Ledger = Mapping[str, Mapping[str, Mapping[str, int]]]


@final
class Key(NamedTuple):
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


def counted(source: bytes, *, leaf: rust.Leaf) -> bool:
    before = source[: leaf.span.start]
    tuple_index = before.endswith(b".") and not before.endswith(b"..")
    return (
        leaf.kind in NUMBERS
        and not tuple_index
        and not ZERO_OR_ONE.fullmatch(leaf.text)
    )


def literals(path: str, *, text: str) -> FrozenList[Sighting]:
    source = text.encode()
    return FrozenList(
        Sighting(
            key=Key(path=path, item=leaf.item, spelling=leaf.text),
            line=leaf.line,
        )
        for leaf in rust.production_leaves(source)
        if counted(source, leaf=leaf)
    )


def sightings(files: Mapping[str, str]) -> FrozenList[Sighting]:
    return FrozenList(
        sighting
        for path, text in files.items()
        if covered(path)
        for sighting in literals(path, text=text)
    )


def counts(found: Sequence[Sighting]) -> FrozenOrderedDict[Key, int]:
    return FrozenOrderedDict(Counter(sighting.key for sighting in found))


def _path_counts(
    path: str, *, items: Mapping[str, Mapping[str, int]]
) -> Iterator[Row]:
    return (
        (Key(path=path, item=item, spelling=spelling), count)
        for item, spellings in items.items()
        for spelling, count in spellings.items()
    )


def flat(ledger: Ledger) -> FrozenOrderedDict[Key, int]:
    return FrozenOrderedDict(
        row
        for path, items in ledger.items()
        for row in _path_counts(path, items=items)
    )


def path_of(row: Row) -> str:
    key, _ = row
    return key.path


def item_of(row: Row) -> str:
    key, _ = row
    return key.item


def item_row(item: str, *, rows: Sequence[Row]) -> str:
    spelt = ", ".join(f"{quoted(key.spelling)} = {n}" for key, n in rows)
    return f"{quoted(item)} = {{ {spelt} }}\n"


def path_section(path: str, *, rows: Sequence[Row]) -> str:
    return f"\n[{quoted(path)}]\n" + "".join(
        item_row(item, rows=FrozenList(group))
        for item, group in groupby(rows, key=item_of)
    )


def written(counted: Counts) -> str:
    return HEADER + "".join(
        path_section(path, rows=FrozenList(group))
        for path, group in groupby(sorted(counted.items()), key=path_of)
    )


def above(
    key: Key, *, found: Sequence[Sighting], limit: int, added: OrderedSet[Place]
) -> FrozenList[str]:
    path, item, spelling = key.path, key.item, key.spelling
    held = FrozenList(seen.line for seen in found if seen.key == key)
    if new := FrozenList(line for line in held if (path, line) in added):
        return FrozenList(
            f"literal: {path}:{line}: `{spelling}` in `{item}` is new behaviour: {MOVE}. If the line only moved, {REWRITE}"
            for line in new
        )
    return FrozenList((
        f"literal ledger: {path}: `{item}` holds {len(held)} `{spelling}` and the ledger lists {limit}: {REWRITE}",
    ))


def _spelling_of(row: Row) -> str:
    key, _ = row
    return key.spelling


def totals(counted: Counts) -> FrozenOrderedDict[str, int]:
    return FrozenOrderedDict(
        (spelling, sum(n for _, n in group))
        for spelling, group in groupby(
            sorted(counted.items(), key=_spelling_of), key=_spelling_of
        )
    )


def findings(
    found: Sequence[Sighting],
    *,
    added: OrderedSet[Place],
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
                key, found=found, limit=listed.get(key, 0), added=added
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
