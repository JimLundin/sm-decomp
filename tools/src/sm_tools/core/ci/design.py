import re
from pathlib import PurePosixPath
from re import IGNORECASE, escape
from typing import Final, final
lazy from collections.abc import Iterable, Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedCollection,
)
from std.consumers import grouped, tallied
from std.record import record
from tree_sitter import Node, Parser
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.repository import rust
from sm_tools.core.repository.rust import RUST, holds_tests

USAGE: Final = """usage: design [BASE]

The engine's shape, measured for reviewers: machine arithmetic per clean crate, the members of
the frame owner's central types, the modules of scenes, game's production and verify's replay,
place and actor names in the frame owner and in replay paths, the exception entries, and the
proof lines per thousand clean source lines. With BASE it measures the merge base too and prints
each count that changed, by how much and where. A report: it exits 0 whatever the change. It
refuses a file it cannot read or parse, naming the cause.
"""
LEDGER: Final = "tools/ledgers/design.toml"
ARITHMETIC: Final = "arithmetic"
MEMBERS: Final = "members"
MODULES: Final = "modules"
NAMES: Final = "names"
EXCEPTIONS: Final = "exceptions"
RATIO: Final = "ratio"
CLEAN: Final = "crates/clean/"
TYPES: Final = "types"
PRODUCTION: Final = "crates/game/src/production/"
PLAYED: Final = PurePosixPath(PRODUCTION) / "played.rs"
REPLAY: Final = "crates/verify/src/replay/"
CENTRAL: Final = FrozenList("Content", "State", "Outputs", "Fault")
FOLDERS: Final = FrozenList("crates/clean/scenes/src/", PRODUCTION, REPLAY)
SCANNED: Final = FrozenList(CLEAN, PRODUCTION, REPLAY)
EXCEPTION_FILES: Final = FrozenList(
    "exceptions.toml",
    "tools/exceptions.toml",
)
CALLS: Final = "calls"
WRAPPING: Final = "Wrapping"
CASTS: Final = FrozenOrderedSet("cast_signed", "cast_unsigned")
PATHS: Final = "paths"
REPLAY_LINES: Final = "verify replay lines per 1000 clean source lines"
TEST_LINES: Final = "clean test lines per 1000 clean source lines"
PER: Final = 1000
BODIES: Final[FrozenOrderedDict[str, str]] = FrozenOrderedDict(
    ("struct_item", "field_declaration"),
    ("enum_item", "enum_variant"),
)
HEADING: Final = (
    "| Measure | Subject | Before | After | Change | Added at |\n"
    "| --- | --- | ---: | ---: | ---: | --- |\n"
)
REVIEW: Final = (
    "Review each increase and decide whether the change justifies it.\n"
)


@final
@record
class Site:
    path: PurePosixPath
    line: int
    text: str


@final
@record
class Held:
    count: int
    sites: FrozenList[Site]


@final
@record
class Tree:
    files: FrozenOrderedDict[PurePosixPath, str]
    excepted: FrozenOrderedDict[PurePosixPath, FrozenList[str]]


@final
@record
class Change:
    measure: str
    subject: str
    before: int
    after: int
    sites: FrozenList[str]


type Subjects = FrozenOrderedDict[str, Held]
type Measured = FrozenOrderedDict[str, Subjects]
NONE: Final = Held(count=0, sites=FrozenList())
NO_SUBJECTS: Final[Subjects] = FrozenOrderedDict()


def sited(sites: Iterable[Site]) -> Held:
    placed = FrozenList.of(sites)
    return Held(count=len(placed), sites=placed)


def subject_of(entry: tuple[str, Site]) -> str:
    subject, _ = entry
    return subject


def called_name(node: Node) -> Node | None:
    if node.type != "call_expression":
        match node.parent, node.next_sibling:
            case Node(type="token_tree"), Node(
                type="token_tree", children=[Node(type="("), *_]
            ):
                return node
            case _:
                return None
    function = node.child_by_field_name("function")
    target = (
        function.child_by_field_name("function")
        if function is not None and function.type == "generic_function"
        else function
    )
    return target and (
        target.child_by_field_name("field")
        or target.child_by_field_name("name")
        or target
    )


def machine_site(
    node: Node,
    *,
    source: bytes,
    crate: str,
) -> tuple[str, Node] | None:
    if (
        node.type in {"identifier", "type_identifier"}
        and crate != f"{CLEAN}{TYPES}"
        and rust.text_of(node, source=source) == WRAPPING
    ):
        return WRAPPING, node
    called = called_name(node)
    if called is not None:
        word = rust.text_of(called, source=source)
        if word.startswith("wrapping_") or word in CASTS:
            return CALLS, called
    return None


def machine(path: PurePosixPath, text: str) -> Iterator[tuple[str, Site]]:
    if not any(word in text for word in ("wrapping_", WRAPPING, *CASTS)):
        return
    crate = "/".join(path.parts[:3])
    source = text.encode()
    root = Parser(RUST).parse(source).root_node
    sites = (
        (found, item)
        for node, item in rust.descendants(
            root, mode=rust.Walk.PRODUCTION, source=source
        )
        if (found := machine_site(node, source=source, crate=crate)) is not None
    )
    for (kind, at), item in sites:
        yield (
            f"{crate} {kind}",
            Site(
                path=path,
                line=at.start_point.row + 1,
                text=f"{'::'.join(item)} {rust.text_of(at, source=source)}",
            ),
        )


def arithmetic(production: OrderedMapping[PurePosixPath, str]) -> Subjects:
    sites = grouped(by=subject_of).reduced(
        (
            entry
            for path, text in production.items()
            if str(path).startswith(CLEAN)
            for entry in machine(path, text)
        )
    )
    return FrozenOrderedDict.of_pairs(
        (key, sited(FrozenList.of(site for _, site in group)))
        for key, group in sorted(sites.items())
    )


def member_sites(
    item: Node,
    *,
    source: bytes,
) -> tuple[str, FrozenList[Site]] | None:
    match (
        item.child_by_field_name("name"),
        item.child_by_field_name("body"),
        BODIES.get(item.type),
    ):
        case Node() as name, Node() as body, str() as member:
            sites = FrozenList.of(
                Site(
                    path=PLAYED,
                    line=part.start_point.row + 1,
                    text=rust.text_of(held, source=source),
                )
                for part in body.children
                if part.type == member
                and (held := part.child_by_field_name("name")) is not None
            )
            return rust.text_of(name, source=source), sites
        case _:
            return None


def members(text: str) -> OrderedMapping[str, FrozenList[Site]]:
    source = text.encode()
    items = Parser(RUST).parse(source).root_node.children
    return FrozenOrderedDict.of_pairs(
        entry
        for item in items
        if (entry := member_sites(item, source=source)) is not None
    )


def central(files: OrderedMapping[PurePosixPath, str]) -> Subjects:
    held = members(files.get(PLAYED, ""))
    empty = FrozenList[Site]()
    return FrozenOrderedDict.of_pairs(
        (f"{PLAYED} {name}", sited(held.get(name, empty))) for name in CENTRAL
    )


def modules(production: OrderedMapping[PurePosixPath, str]) -> Subjects:
    return FrozenOrderedDict.of_pairs(
        (
            folder,
            sited(
                FrozenList.of(
                    Site(path=path, line=0, text="")
                    for path in production
                    if str(path).startswith(folder)
                )
            ),
        )
        for folder in FOLDERS
    )


def spoken(path: PurePosixPath, text: str, *, word: str) -> Iterator[Site]:
    said = re.compile(escape(word), IGNORECASE)
    return (
        Site(path=path, line=number, text=line.strip())
        for number, line in enumerate(text.splitlines(), start=1)
        for _ in said.finditer(line)
    )


def names(
    files: OrderedMapping[PurePosixPath, str],
    lexicon: OrderedSequence[str],
) -> Subjects:
    words = FrozenList.of(word.lower() for word in lexicon)
    played = files.get(PLAYED, "")
    carrying = FrozenList.of(
        Site(path=path, line=0, text="")
        for path in files
        if str(path).startswith(REPLAY)
        and any(
            word in str(path).removeprefix(REPLAY).lower() for word in words
        )
    )
    return FrozenOrderedDict(
        *(
            (f"{PLAYED} {word}", sited(spoken(PLAYED, played, word=word)))
            for word in words
        ),
        (f"{REPLAY} {PATHS}", sited(carrying)),
    )


def exceptions(
    excepted: OrderedMapping[PurePosixPath, FrozenList[str]],
) -> Subjects:
    return FrozenOrderedDict.of_pairs(
        (
            path,
            sited(
                FrozenList.of(
                    Site(path=PurePosixPath(path), line=0, text=entry)
                    for entry in excepted.get(PurePosixPath(path), ())
                )
            ),
        )
        for path in EXCEPTION_FILES
    )


def lines(texts: OrderedSequence[str]) -> int:
    return sum(len(text.splitlines()) for text in texts)


def per_source(count: int, source: int) -> Held:
    return Held(
        count=count * PER // source if source else 0, sites=FrozenList()
    )


def ratio(files: OrderedMapping[PurePosixPath, str]) -> Subjects:
    clean = FrozenOrderedDict.of_pairs(
        (path, text)
        for path, text in files.items()
        if str(path).startswith(CLEAN)
    )
    source = lines(
        FrozenList.of(
            t for path, t in clean.items() if not holds_tests(str(path))
        )
    )
    tests = lines(
        FrozenList.of(t for path, t in clean.items() if holds_tests(str(path)))
    )
    replay = lines(
        FrozenList.of(
            text
            for path, text in files.items()
            if str(path).startswith(REPLAY) and not holds_tests(str(path))
        )
    )
    return FrozenOrderedDict(
        (REPLAY_LINES, per_source(replay, source)),
        (TEST_LINES, per_source(tests, source)),
    )


def measured(tree: Tree, lexicon: OrderedSequence[str]) -> Measured:
    production = FrozenOrderedDict.of_pairs(
        (path, text)
        for path, text in tree.files.items()
        if not holds_tests(str(path))
    )
    return FrozenOrderedDict(
        (ARITHMETIC, arithmetic(production)),
        (MEMBERS, central(tree.files)),
        (MODULES, modules(production)),
        (NAMES, names(tree.files, lexicon)),
        (EXCEPTIONS, exceptions(tree.excepted)),
        (RATIO, ratio(tree.files)),
    )


def shown(site: Site) -> str:
    if site.line:
        return f"{site.path}:{site.line}"
    return f"{site.path} {site.text}".strip()


def same(site: Site) -> tuple[str, str]:
    return str(site.path), site.text


def _site_order(site: Site) -> tuple[str, int]:
    return str(site.path), site.line


def added(before: Held, after: Held) -> FrozenList[str]:
    held = tallied().reduced(same(site) for site in before.sites)
    new = (
        site
        for key, sites in grouped(by=same).reduced(after.sites).items()
        for site in sites[held.get(key, 0) :]
    )
    placed = sorted(new, key=_site_order)
    distinct = FrozenOrderedSet.of(shown(site) for site in placed)
    return FrozenList.of(distinct)


def changed_subjects(
    measure: str,
    before: Subjects,
    *,
    after: Subjects,
) -> Iterator[Change]:
    def compare(subject: str) -> Change | None:
        was = before.get(subject, NONE)
        now = after.get(subject, NONE)
        if was.count == now.count:
            return None
        return Change(
            measure=measure,
            subject=subject,
            before=was.count,
            after=now.count,
            sites=added(was, now),
        )

    return (
        change
        for subject in FrozenOrderedSet(*after, *before)
        if (change := compare(subject)) is not None
    )


def changes(base: Measured, head: Measured) -> OrderedSequence[Change]:
    return FrozenList.of(
        change
        for measure, after in head.items()
        for change in changed_subjects(
            measure, base.get(measure, NO_SUBJECTS), after=after
        )
    )


def totals(held: Measured) -> OrderedMapping[str, int]:
    return FrozenOrderedDict.of_pairs(
        (measure, sum(subject.count for subject in subjects.values()))
        for measure, subjects in held.items()
    )


def against(
    held: Measured,
    thresholds: OrderedMapping[str, int],
    *,
    measures: OrderedCollection[str],
) -> str:
    total = totals(held)
    return "".join(
        f"\n`{measure}` totals {total.get(measure, 0)}, "
        + ("above" if total.get(measure, 0) > limit else "within")
        + f" the provisional review threshold of {limit}.\n"
        for measure, limit in thresholds.items()
        if measure in measures
    )


def row(change: Change) -> str:
    cells = (
        change.measure,
        change.subject,
        change.before,
        change.after,
        f"{change.after - change.before:+d}",
        ", ".join(change.sites),
    )
    return f"| {' | '.join(str(cell) for cell in cells)} |\n"


def report(
    found: OrderedSequence[Change],
    head: Measured,
    *,
    thresholds: OrderedMapping[str, int],
    base: str,
) -> str:
    title = f"## Design measurements since {base[:9]}\n\n"
    if not found:
        return f"{title}No measured count changed.\n"
    rows = "".join(row(change) for change in found)
    changed = FrozenOrderedSet.of(change.measure for change in found)
    return f"{title}{HEADING}{rows}{against(head, thresholds, measures=changed)}\n{REVIEW}"


def absolute(held: Measured, thresholds: OrderedMapping[str, int]) -> str:
    rows = "".join(
        f"| {measure} | {subject} | {found.count} |\n"
        for measure, subjects in held.items()
        for subject, found in subjects.items()
    )
    return (
        "## Design measurements\n\n"
        "| Measure | Subject | Count |\n| --- | --- | ---: |\n"
        f"{rows}{against(held, thresholds, measures=FrozenList.of(held))}"
    )
