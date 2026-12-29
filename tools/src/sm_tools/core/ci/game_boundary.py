from itertools import pairwise
from typing import Final

from std.collections import FrozenList, FrozenOrderedSet
lazy from std.collections import OrderedMapping, OrderedSequence, OrderedSet

from sm_tools.core.ci.game_source import GAME, Place, quoted
from sm_tools.core.repository import rust
from sm_tools.core.repository.rust import (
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
    "production/systems",
    "production/flight_admission",
    "production/front_end_admission",
    "production/journey",
    "production/room_admission",
    "production/saved_arrival",
    "production/scene_mode",
    "production/played/front_end/continuation",
    "production/played/front_end/schedule",
    "production/played/front_end/intro_cannon",
    "production/played/departure/frame",
    "production/played/intro/playback",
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
    " tools/src/sm_tools/core/ci/game_boundary.py). Put an encoder under exact/"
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

type Ledger = OrderedMapping[str, int]
type Found = OrderedMapping[str, OrderedSequence[int]]


def platform(module_path: str) -> bool:
    return any(
        module_path in {module, f"{module}.rs"}
        or module_path.startswith(f"{module}/")
        for module in PLATFORM
    )


def scanned(git_name: str) -> bool:
    return not holds_tests(git_name) and not platform(
        git_name.removeprefix(GAME)
    )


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
    groups = found.values()
    total = sum(map(len, groups))
    return f"game boundary: {len(found)} modules, {total} decisions\n"


def new_lines(
    ledger_key: str,
    *,
    lines: OrderedSequence[int],
    added: OrderedSet[Place],
) -> str:
    new = sorted(FrozenOrderedSet(n for n in lines if (ledger_key, n) in added))
    return ", ".join(map(str, new)) if new else "it moved here"


def against_ledger(
    ledger_key: str,
    *,
    lines: OrderedSequence[int],
    added: OrderedSet[Place],
    ledger: Ledger,
) -> str | None:
    held = f"game boundary: {ledger_key} holds {len(lines)} decisions"
    match ledger.get(ledger_key):
        case None:
            return f"game boundary: {ledger_key} is a module outside game's platform. {FIX}"
        case listed if len(lines) > listed:
            where = new_lines(ledger_key, lines=lines, added=added)
            return f"{held} and the ledger lists {listed}; the change adds them at lines {where}. {FIX}"
        case listed if len(lines) < listed:
            return f"{held} and the ledger lists {listed}: lower it; {REWRITE}"
        case _:
            return None


def against_base(ledger_key: str, *, count: int, at_base: Ledger) -> str | None:
    match at_base.get(ledger_key):
        case None:
            return f"game boundary: the ledger adds {ledger_key}, and it only shrinks. {FIX}"
        case before if count > before:
            return f"game boundary: the ledger lists {count} decisions in {ledger_key}, {before} at the base, and it only shrinks. {FIX}"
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
