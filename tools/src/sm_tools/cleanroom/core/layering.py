from dataclasses import dataclass
lazy from collections.abc import Container, Iterator, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

lazy from sm_tools.cleanroom.core.tokens import Toks

ROOTS = FrozenOrderedSet(("crate", "super", "self"))
QUALIFIERS = FrozenOrderedSet(("::", "."))
LEAVES = FrozenList(("lib", "main", "mod"))
CFG_TEST_LENGTH = 7
ONE_WAY = "modules import in one direction only"


@dataclass(frozen=True, slots=True)
class Edge:
    source: str
    target: str
    file: int
    line: int


@dataclass(frozen=True, slots=True)
class Cycle:
    file: int
    detail: str


def leaf_parent(stem: str, leaf: str) -> str | None:
    rest = stem.removesuffix(leaf)
    whole = stem.endswith(leaf) and (not rest or rest.endswith("/"))
    return rest.rstrip("/") if whole else None


def module_of(path: str) -> str:
    stem = path.removesuffix(".rs")
    parents = (leaf_parent(stem, leaf) for leaf in LEAVES)
    module = next((rest for rest in parents if rest is not None), stem)
    return f"crate::{module.replace('/', '::')}" if module else "crate"


def parent(module: str) -> str:
    up, separator, _ = module.rpartition("::")
    return up if separator else module


def test_spans(toks: Toks) -> Iterator[range]:
    at = 0
    while at < toks.size:
        test = toks.cfg_test_at(at)
        end = toks.after_item(at + CFG_TEST_LENGTH) if test else at + 1
        yield from (range(at, end),) if test else ()
        at = end


def test_items(toks: Toks) -> FrozenOrderedSet[int]:
    return FrozenOrderedSet(
        index for span in test_spans(toks) for index in span
    )


@dataclass(frozen=True, slots=True)
class Walk:
    toks: Toks
    modules: Container[str]
    source: str
    file: int

    def step(self, at: int, current: str) -> str | None:
        name = self.toks.text(at)
        child = f"{current}::{name}"
        match name:
            case "super":
                return parent(current)
            case "crate":
                return "crate"
            case "self":
                return current
            case _:
                return child if child in self.modules else None

    def path_end(self, at: int, current: str) -> tuple[int, str]:
        toks = self.toks
        while at < toks.size and toks.word(at):
            following = self.step(at, current)
            if following is None:
                break
            current = following
            if toks.text(at + 1) != "::":
                break
            at += 2
        return at, current

    def group(self, open_at: int, target: str) -> Iterator[Edge]:
        toks = self.toks
        for index, depth in toks.levels(
            open_at + 1, toks.after_group(open_at) - 1
        ):
            first = index == open_at + 1 or toks.text(index - 1) == ","
            if depth == 0 and first:
                yield from self.references(index, target)

    def references(self, at: int, current: str) -> Iterator[Edge]:
        end_at, target = self.path_end(at, current)
        if self.toks.text(end_at) == "{":
            yield from self.group(end_at, target)
        elif target != self.source:
            yield Edge(self.source, target, self.file, self.toks.line(at))


def starts_path(toks: Toks, at: int, skip: Container[int]) -> bool:
    return (
        at not in skip
        and toks.word(at)
        and toks.text(at + 1) == "::"
        and toks.text(at - 1) not in QUALIFIERS
    )


def file_edges(
    toks: Toks, modules: Container[str], source: str, file: int
) -> Iterator[Edge]:
    skip = test_items(toks)
    walk = Walk(toks, modules, source, file)
    for at in toks.indices():
        word = toks.text(at)
        rooted = word in ROOTS or f"{source}::{word}" in modules
        if starts_path(toks, at, skip) and rooted:
            yield from walk.references(at, source)


def reachable(edges: Sequence[Edge], start: str) -> FrozenOrderedSet[str]:
    seen = FrozenOrderedSet((start,))
    frontier = FrozenOrderedSet((start,))
    while frontier:
        found = FrozenOrderedSet(
            edge.target for edge in edges if edge.source in frontier
        )
        frontier = FrozenOrderedSet(m for m in found if m not in seen)
        seen |= found
    return seen


def reaches(edges: Sequence[Edge], start: str, goal: str) -> bool:
    seen = reachable(edges, start)
    return any(edge.target == goal for edge in edges if edge.source in seen)


def unique(edges: Sequence[Edge]) -> FrozenList[Edge]:
    first = FrozenOrderedDict(
        ((edge.source, edge.target), index)
        for index, edge in reversed(FrozenList(enumerate(edges)))
    )
    return FrozenList(
        edge
        for index, edge in enumerate(edges)
        if first.get((edge.source, edge.target)) == index
    )


def cycle(edge: Edge) -> Cycle:
    names = f"{edge.source} names {edge.target}"
    reach = f"{edge.target} reaches {edge.source}"
    return Cycle(
        edge.file, f"line {edge.line}: {names}, and {reach}: {ONE_WAY}"
    )


def layering(files: Sequence[tuple[str, Toks]]) -> FrozenList[Cycle]:
    modules = FrozenOrderedSet(module_of(path) for path, _ in files)
    edges = unique(
        FrozenList(
            edge
            for file, (path, toks) in enumerate(files)
            for edge in file_edges(toks, modules, module_of(path), file)
        )
    )
    return FrozenList(
        cycle(edge)
        for edge in edges
        if reaches(edges, edge.target, edge.source)
    )
