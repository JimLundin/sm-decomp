from itertools import accumulate
from typing import Final, NewType, final
lazy from collections.abc import Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSequence,
    OrderedSet,
)
from std.record import record

from sm_tools.core.cleanroom.tokens import Jump, cfg_test_at
lazy from sm_tools.core.cleanroom.tokens import Toks

ROOTS: Final = FrozenOrderedSet("crate", "super", "self")
QUALIFIERS: Final = FrozenOrderedSet("::", ".")
LEAVES: Final = FrozenList("lib", "main", "mod")
CFG_TEST_LENGTH: Final = 7
ONE_WAY: Final = "modules import in one direction only"

ModuleName = NewType("ModuleName", str)


@final
@record
class Edge:
    source: ModuleName
    target: ModuleName
    file: int
    line: int


@final
@record
class Cycle:
    file: int
    detail: str


def leaf_parent(stem: str, *, leaf: str) -> str | None:
    rest = stem.removesuffix(leaf)
    whole = stem.endswith(leaf) and (not rest or rest.endswith("/"))
    return rest.rstrip("/") if whole else None


def module_of(source_name: str) -> ModuleName:
    stem = source_name.removesuffix(".rs")
    parents = (leaf_parent(stem, leaf=leaf) for leaf in LEAVES)
    module = next((rest for rest in parents if rest is not None), stem)
    return ModuleName(
        f"crate::{module.replace('/', '::')}" if module else "crate"
    )


def parent(module: ModuleName) -> ModuleName:
    up, separator, _ = module.rpartition("::")
    return ModuleName(up) if separator else module


def test_span(toks: Toks, *, at: int) -> Jump[range]:
    if not cfg_test_at(toks, at):
        return Jump(resume=at + 1)
    end = toks.after_item(at + CFG_TEST_LENGTH)
    return Jump(
        found=FrozenList(range(at, end)),
        resume=end,
    )


def test_spans(toks: Toks) -> Iterator[range]:
    def advance(jump: Jump[range], at: int) -> Jump[range]:
        return jump.skipped() if jump.held(at) else test_span(toks, at=at)

    jumps = accumulate(toks.indices(), advance, initial=Jump[range](resume=0))
    return (span for jump in jumps for span in jump.found)


def test_items(toks: Toks) -> OrderedSet[int]:
    return FrozenOrderedSet.of(
        index for span in test_spans(toks) for index in span
    )


@final
@record
class Walk:
    toks: Toks
    modules: FrozenOrderedSet[ModuleName]
    source: ModuleName
    file: int

    def step(self, at: int, *, current: ModuleName) -> ModuleName | None:
        name = self.toks.text(at)
        child = ModuleName(f"{current}::{name}")
        match name:
            case "super":
                return parent(current)
            case "crate":
                return ModuleName("crate")
            case "self":
                return current
            case _:
                return child if child in self.modules else None

    def path_end(
        self,
        at: int,
        *,
        current: ModuleName,
    ) -> tuple[int, ModuleName]:
        toks = self.toks
        if not (at < toks.size and toks.word(at)):
            return at, current
        following = self.step(at, current=current)
        if following is None:
            return at, current
        if toks.text(at + 1) != "::":
            return at, following
        return self.path_end(at + 2, current=following)

    def group(self, open_at: int, *, target: ModuleName) -> Iterator[Edge]:
        toks = self.toks
        for index, depth in toks.levels(
            open_at + 1, end=toks.after_group(open_at) - 1
        ):
            first = index == open_at + 1 or toks.text(index - 1) == ","
            if depth == 0 and first:
                yield from self.references(index, current=target)

    def references(self, at: int, *, current: ModuleName) -> Iterator[Edge]:
        end_at, target = self.path_end(at, current=current)
        if self.toks.text(end_at) == "{":
            yield from self.group(end_at, target=target)
        elif target != self.source:
            yield Edge(
                source=self.source,
                target=target,
                file=self.file,
                line=self.toks.line(at),
            )

    def edges(self) -> Iterator[Edge]:
        skip = test_items(self.toks)
        for at in self.toks.indices():
            word = self.toks.text(at)
            rooted = word in ROOTS or f"{self.source}::{word}" in self.modules
            if starts_path(self.toks, at=at, skip=skip) and rooted:
                yield from self.references(at, current=self.source)


def starts_path(toks: Toks, *, at: int, skip: OrderedSet[int]) -> bool:
    return (
        at not in skip
        and toks.word(at)
        and toks.text(at + 1) == "::"
        and toks.text(at - 1) not in QUALIFIERS
    )


def grown(
    edges: OrderedSequence[Edge],
    *,
    seen: OrderedSet[ModuleName],
    frontier: OrderedSet[ModuleName],
) -> FrozenOrderedSet[ModuleName]:
    if not frontier:
        return FrozenOrderedSet.of(seen)
    found = FrozenOrderedSet.of(
        edge.target for edge in edges if edge.source in frontier
    )
    return grown(
        edges,
        seen=FrozenOrderedSet(*seen, *found),
        frontier=FrozenOrderedSet.of(m for m in found if m not in seen),
    )


def reachable(
    edges: OrderedSequence[Edge],
    *,
    start: ModuleName,
) -> FrozenOrderedSet[ModuleName]:
    first = FrozenOrderedSet(start)
    return grown(edges, seen=first, frontier=first)


def reaches(
    edges: OrderedSequence[Edge],
    *,
    start: ModuleName,
    goal: ModuleName,
) -> bool:
    seen = reachable(edges, start=start)
    return any(edge.target == goal for edge in edges if edge.source in seen)


def unique(edges: OrderedSequence[Edge]) -> OrderedSequence[Edge]:
    indexed = FrozenList.of(enumerate(edges))
    first = FrozenOrderedDict.of_pairs(
        ((edge.source, edge.target), index) for index, edge in reversed(indexed)
    )
    return FrozenList.of(
        edge
        for index, edge in enumerate(edges)
        if first.get((edge.source, edge.target)) == index
    )


def cycle(edge: Edge) -> Cycle:
    names = f"{edge.source} names {edge.target}"
    reach = f"{edge.target} reaches {edge.source}"
    return Cycle(
        file=edge.file,
        detail=f"line {edge.line}: {names}, and {reach}: {ONE_WAY}",
    )


def layering(files: OrderedSequence[tuple[str, Toks]]) -> Iterator[Cycle]:
    modules = FrozenOrderedSet.of(module_of(path) for path, _ in files)
    edges = unique(
        FrozenList.of(
            edge
            for file, (path, toks) in enumerate(files)
            for edge in Walk(
                toks=toks, modules=modules, source=module_of(path), file=file
            ).edges()
        )
    )
    return (
        cycle(edge)
        for edge in edges
        if reaches(edges, start=edge.target, goal=edge.source)
    )
