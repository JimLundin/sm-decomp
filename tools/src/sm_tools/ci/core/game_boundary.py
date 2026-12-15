from itertools import pairwise
from typing import Final

from std.collections import FrozenList, FrozenOrderedSet
lazy from std.collections import (
    OrderedSequence,
    OrderedSet,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.ci.core.game_source import GAME, Place, quoted
from sm_tools.repository.core import rust
from sm_tools.repository.core.rust import (
    Leaf,
    Span,
    holds_tests,
    production_leaves,
)

USAGE: Final = "usage: game-boundary BASE|--write\n"
LEDGER: Final = "tools/ledgers/game_boundary.toml"
REWRITE: Final = "`game-boundary --write` rewrites the ledger"
HEADER: Final = (
    "# The decisions of each module of game outside its platform; it only"
    " shrinks.\n# `game-boundary --write` rewrites it from the working tree.\n"
)
PLATFORM: Final = FrozenList((
    "lib.rs",
    "content",
    "frame",
    "world",
    "exact",
    "commit",
    "intent.rs",
    "state/mod.rs",
    "state/render.rs",
    "state/video.rs",
    "state/video_flags.rs",
    "state/sram",
))
FIX: Final = (
    "Game holds only its platform: the content loader, the loop runner, the"
    " encoders and the outputs (`PLATFORM` in"
    " tools/src/sm_tools/ci/core/game_boundary.py). Put an encoder under exact/"
    " and an output under state/; report a decision of the game as a finding"
    " for a clean round (.agents/skills/integrator/SKILL.md, step 2)"
)
SETTLED: Final = FrozenOrderedSet((
    "if",
    "while",
    "loop",
    "=>",
    "==",
    "!=",
    "<=",
    ">=",
))
NOT_A_LOOP: Final = FrozenOrderedSet(("impl_item", "for_lifetimes"))
END: Final = Leaf(
    kind="", text="", parent="", item="", line=0, span=Span(start=0, end=0)
)

type Ledger = ReadableMapping[str, int]
type Found = ReadableMapping[str, ReadableSequence[int]]


def platform(path: str) -> bool:
    return any(
        path in {module, f"{module}.rs"} or path.startswith(f"{module}/")
        for module in PLATFORM
    )


def scanned(path: str) -> bool:
    return not holds_tests(path) and not platform(path.removeprefix(GAME))


def spaced(source: bytes, *, span: rust.Span) -> bool:
    before = source[span.start - 1 : span.start]
    return before == b" " == source[span.end : span.end + 1]


def decides(source: bytes, *, leaf: rust.Leaf, after: rust.Leaf) -> bool:
    match leaf.kind:
        case kind if kind in SETTLED:
            return True
        case "for":
            return leaf.parent not in NOT_A_LOOP and after.kind != "<"
        case "identifier":
            return leaf.text == "matches" and after.kind == "!"
        case "<" | ">":
            return leaf.parent == "binary_expression" or (
                leaf.parent == "token_tree" and spaced(source, span=leaf.span)
            )
        case _:
            return False


def decisions(text: str) -> FrozenList[int]:
    source = text.encode()
    leaves = production_leaves(source)
    return FrozenList(
        sorted(
            leaf.line
            for leaf, after in pairwise((*leaves, END))
            if decides(source, leaf=leaf, after=after)
        )
    )


def written(found: Found) -> str:
    return HEADER + "".join(
        f"\n[{quoted(path)}]\ndecisions = {len(lines)}\n"
        for path, lines in sorted(found.items())
    )


def summary(found: Found) -> str:
    total = sum(map(len, found.values()))
    return f"game boundary: {len(found)} modules, {total} decisions\n"


def new_lines(
    path: str, *, lines: ReadableSequence[int], added: OrderedSet[Place]
) -> str:
    new = sorted(FrozenOrderedSet(n for n in lines if (path, n) in added))
    return ", ".join(map(str, new)) if new else "it moved here"


def against_ledger(
    path: str,
    *,
    lines: ReadableSequence[int],
    added: OrderedSet[Place],
    ledger: Ledger,
) -> str | None:
    held = f"game boundary: {path} holds {len(lines)} decisions"
    match ledger.get(path):
        case None:
            return f"game boundary: {path} is a module outside game's platform. {FIX}"
        case listed if len(lines) > listed:
            where = new_lines(path, lines=lines, added=added)
            return f"{held} and the ledger lists {listed}; the change adds them at lines {where}. {FIX}"
        case listed if len(lines) < listed:
            return f"{held} and the ledger lists {listed}: lower it; {REWRITE}"
        case _:
            return None


def against_base(path: str, *, count: int, at_base: Ledger) -> str | None:
    match at_base.get(path):
        case None:
            return f"game boundary: the ledger adds {path}, and it only shrinks. {FIX}"
        case before if count > before:
            return f"game boundary: the ledger lists {count} decisions in {path}, {before} at the base, and it only shrinks. {FIX}"
        case _:
            return None


def findings(
    found: Found,
    *,
    added: OrderedSet[Place],
    ledger: Ledger,
    at_base: Ledger | None,
) -> OrderedSequence[str]:
    held = (
        against_ledger(path, lines=lines, added=added, ledger=ledger)
        for path, lines in sorted(found.items())
    )
    gone = (
        f"game boundary: the ledger lists {path}, which game no longer holds outside its platform: remove it; {REWRITE}"
        for path in sorted(ledger)
        if path not in found
    )
    shrunk = (
        against_base(path, count=count, at_base=at_base)
        for path, count in sorted(ledger.items())
        if at_base is not None
    )
    return FrozenList(
        finding for finding in (*held, *gone, *shrunk) if finding is not None
    )
