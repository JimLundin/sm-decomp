from itertools import chain
lazy from collections.abc import Iterator, Mapping

from ordered.types import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from tree_sitter import Parser

from sm_tools.ci.core.game_source import quoted
from sm_tools.repository.core import rust
from sm_tools.repository.core.rust import RUST, holds_tests

USAGE = "usage: design BASE|--write\n"
LEDGER = "tools/ledgers/design.toml"
REWRITE = "`design --write` rewrites the ledger"
HEADER = (
    "# Measures of the engine's shape; each count only shrinks.\n"
    "# `design --write` rewrites it from the working tree.\n"
)
ARITHMETIC = "arithmetic"
MEMBERS = "members"
MODULES = "modules"
CLEAN = "crates/clean/"
PLAYED = "crates/game/src/production/played.rs"
CENTRAL = FrozenOrderedDict((
    (PLAYED, FrozenOrderedSet(("Content", "Fault", "Outputs", "State"))),
))
FOLDERS = FrozenList((
    "crates/clean/scenes/src/",
    "crates/game/src/production/",
    "crates/verify/src/replay/",
))
SCANNED = FrozenList((CLEAN, "crates/game/src/", "crates/verify/src/"))
NAMES = FrozenOrderedSet(("identifier", "field_identifier"))
CASTS = FrozenOrderedSet(("cast_signed", "cast_unsigned"))
BODIES: FrozenOrderedDict[str, str] = FrozenOrderedDict((
    ("struct_item", "field_declaration"),
    ("enum_item", "enum_variant"),
))
NAMED_RULE = (
    "A clean model names the rule: write the comparison, or call a quantity"
    " type's method that says what wraps and why (MODEL §1 decision 44)"
)
NO_ACTOR = (
    "The frame's owner names no actor: an actor reports through the shared"
    " outputs, reads its content by kind and carries its own faults"
)
ROWS = (
    "A scene, a room or an actor is rows of data stepped by one mechanism,"
    " and one comparison verifies them: it adds no module here"
)
FIX: FrozenOrderedDict[str, str] = FrozenOrderedDict((
    (ARITHMETIC, NAMED_RULE),
    (MEMBERS, NO_ACTOR),
    (MODULES, ROWS),
))

type Counts = Mapping[str, int]
type Ledger = Mapping[str, Counts]


def arithmetic(text: str) -> int:
    return sum(
        leaf.kind in NAMES
        and (leaf.text.startswith("wrapping_") or leaf.text in CASTS)
        for leaf in rust.production_leaves(text.encode())
    )


def members(text: str) -> FrozenOrderedDict[str, int]:
    source = text.encode()
    items = Parser(RUST).parse(source).root_node.children
    return FrozenOrderedDict(
        (
            rust.text_of(source, name),
            sum(part.type == member for part in body.children),
        )
        for item in items
        if (member := BODIES.get(item.type)) is not None
        and (name := item.child_by_field_name("name")) is not None
        and (body := item.child_by_field_name("body")) is not None
    )


def central(files: Mapping[str, str]) -> Iterator[tuple[str, int]]:
    for path, names in CENTRAL.items():
        held = members(files.get(path, ""))
        yield from ((f"{path} {name}", held.get(name, 0)) for name in names)


def found(files: Mapping[str, str]) -> FrozenOrderedDict[str, Counts]:
    production = FrozenOrderedDict(
        (path, text) for path, text in files.items() if not holds_tests(path)
    )
    wraps = (
        (path, arithmetic(text))
        for path, text in production.items()
        if path.startswith(CLEAN)
    )
    folders = (
        (folder, sum(path.startswith(folder) for path in production))
        for folder in FOLDERS
    )
    return FrozenOrderedDict((
        (
            ARITHMETIC,
            FrozenOrderedDict((path, count) for path, count in wraps if count),
        ),
        (MEMBERS, FrozenOrderedDict(central(files))),
        (MODULES, FrozenOrderedDict(folders)),
    ))


def written(held: Ledger) -> str:
    return HEADER + "".join(
        f"\n[{measure}]\n"
        + "".join(f"{quoted(k)} = {n}\n" for k, n in sorted(counts.items()))
        for measure, counts in held.items()
    )


def summary(held: Ledger) -> str:
    totals = ", ".join(
        f"{measure} {sum(counts.values())}" for measure, counts in held.items()
    )
    return f"design: {totals}\n"


def against_ledger(
    measure: str, subject: str, count: int, ledger: Counts
) -> str | None:
    held = f"design: {measure}: {subject} holds {count}"
    match ledger.get(subject):
        case None:
            return f"{held} and the ledger does not list it. {FIX.get(measure, '')}"
        case listed if count > listed:
            return (
                f"{held} and the ledger lists {listed}. {FIX.get(measure, '')}"
            )
        case listed if count < listed:
            return f"{held} and the ledger lists {listed}: lower it; {REWRITE}"
        case _:
            return None


def against_base(
    measure: str, subject: str, count: int, at_base: Counts
) -> str | None:
    match at_base.get(subject):
        case None:
            return f"design: {measure}: the ledger adds {subject}, and it only shrinks. {FIX.get(measure, '')}"
        case before if count > before:
            return f"design: {measure}: the ledger lists {count} for {subject}, {before} at the base, and it only shrinks. {FIX.get(measure, '')}"
        case _:
            return None


def measured(
    measure: str, now: Counts, ledger: Counts, at_base: Counts | None
) -> Iterator[str | None]:
    yield from (
        against_ledger(measure, subject, count, ledger)
        for subject, count in sorted(now.items())
    )
    yield from (
        f"design: {measure}: the ledger lists {subject}, which holds none now: remove it; {REWRITE}"
        for subject in sorted(ledger)
        if subject not in now
    )
    if at_base is not None:
        yield from (
            against_base(measure, subject, count, at_base)
            for subject, count in sorted(ledger.items())
        )


def findings(
    now: Ledger, ledger: Ledger, at_base: Ledger | None
) -> FrozenList[str]:
    every = chain.from_iterable(
        measured(
            measure,
            counts,
            ledger.get(measure, {}),
            at_base.get(measure, {}) if at_base is not None else None,
        )
        for measure, counts in now.items()
    )
    return FrozenList(finding for finding in every if finding is not None)
