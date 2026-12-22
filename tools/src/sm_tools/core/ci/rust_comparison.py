from difflib import SequenceMatcher
from typing import Final, final
from unicodedata import category
lazy from collections.abc import Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    grouped,
    tally,
)
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSequence

CONTEXT_RADIUS: Final = 2


@final
@record
class Finding:
    path: str
    line: int
    message: str
    rule: str
    crate: str


type Sources = OrderedMapping[str, OrderedSequence[str]]
type Findings = FrozenList[Finding]
type Context = tuple[FrozenList[str], str, FrozenList[str]]
type Site = tuple[int, str, str]
type Group = tuple[str, str]
type Counts = FrozenOrderedDict[Group, int]
type CountedContexts = OrderedMapping[Context, int]


@final
@record
class Pair:
    base: Finding
    head: Finding


@final
@record
class Ambiguity:
    base: Findings
    head: Findings


@final
@record
class Comparison:
    additions: Findings
    removals: Findings
    remaining: FrozenList[Pair]
    ambiguities: FrozenList[Ambiguity]


@final
@record
class Partition:
    base: Findings
    head: Findings


@final
@record
class Matches:
    remaining: FrozenList[Pair]
    unmatched: Partition


@final
@record
class Source:
    lines: FrozenList[str]
    by_number: FrozenOrderedDict[int, str]


@final
@record
class SourcePair:
    base: Source
    head: Source


def _source(lines: OrderedSequence[str]) -> Source:
    return Source(
        lines=FrozenList(lines),
        by_number=FrozenOrderedDict(enumerate(lines, 1)),
    )


def _context(source: Source, line: int) -> Context:
    lines = source.lines
    index = line - 1
    return (
        FrozenList(lines[max(0, index - CONTEXT_RADIUS) : index]),
        source.by_number.get(line, ""),
        FrozenList(lines[line : line + CONTEXT_RADIUS]),
    )


def _contexts(source: Source) -> CountedContexts:
    return tally(_context(source, line) for line in source.by_number)


def _confirmed_line(
    source: SourcePair,
    base_line: int,
    head_line: int,
    context_counts: tuple[CountedContexts, CountedContexts],
    line_counts: tuple[OrderedMapping[str, int], OrderedMapping[str, int]],
) -> bool:
    base_count, head_count = line_counts
    base_contexts, head_contexts = context_counts
    before = _context(source.base, base_line)
    after = _context(source.head, head_line)
    if (
        before == after
        and base_contexts.get(before) == head_contexts.get(after) == 1
    ):
        return True
    left_base, text, right_base = before
    left_head, _, right_head = after
    shared_neighbor = (
        bool(left_base and left_head)
        and next(reversed(left_base)) == next(reversed(left_head))
    ) or (
        bool(right_base and right_head)
        and next(iter(right_base)) == next(iter(right_head))
    )
    return shared_neighbor and base_count.get(text) == head_count.get(text) == 1


def _equal_prefix(lines: Iterator[tuple[str, str]], *, size: int) -> int:
    return next(
        (index for index, (old, new) in enumerate(lines) if old != new),
        size,
    )


def _single_insertion(
    before: FrozenList[str], after: FrozenList[str]
) -> Iterator[tuple[int, int]] | None:
    size = len(before)
    shift = len(after) - size
    if shift <= 0:
        return None
    prefix = _equal_prefix(zip(before, after, strict=False), size=size)
    tail = zip(reversed(before), reversed(after), strict=False)
    suffix = _equal_prefix(tail, size=size)
    if prefix + suffix != size:
        return None
    # Exactly one insertion position preserves the full shorter file in order.
    return (
        (line, line if line <= prefix else line + shift)
        for line in range(1, size + 1)
    )


def _contained_file(source: SourcePair) -> Iterator[tuple[int, int]] | None:
    before, after = source.base.lines, source.head.lines
    if len(before) > len(after):
        found = _contained_file(SourcePair(base=source.head, head=source.base))
        return None if found is None else ((new, old) for old, new in found)
    insertion = _single_insertion(before, after)
    if insertion is not None:
        return insertion
    # Source lines arrive without their delimiters, so a match cannot begin or
    # end partway through a line.
    block = "\n" + "\n".join(before) + "\n"
    text = "\n" + "\n".join(after) + "\n"
    offset = text.find(block)
    if offset < 0 or text.rfind(block) != offset:
        return None
    shift = text.count("\n", 0, offset)
    return ((line, line + shift) for line in range(1, len(before) + 1))


def _diff_lines(source: SourcePair) -> Iterator[tuple[int, int]]:
    before, after = source.base.lines, source.head.lines
    if before == after:
        yield from ((line, line) for line in range(1, len(before) + 1))
        return
    contained = _contained_file(source)
    if contained is not None:
        yield from contained
        return
    # Check source context before accepting a correspondence that could depend
    # on a diff tie-break between repeated lines.
    blocks = SequenceMatcher(None, before, after).get_matching_blocks()
    context_counts = (_contexts(source.base), _contexts(source.head))
    line_counts = (tally(before), tally(after))
    for old, new, size in blocks:
        for offset in range(1, size + 1):
            if _confirmed_line(
                source, old + offset, new + offset, context_counts, line_counts
            ):
                yield old + offset, new + offset


def _site(finding: Finding) -> Site:
    return finding.line, finding.rule, finding.message


def _order(finding: Finding) -> tuple[str, Site, str]:
    return finding.path, _site(finding), finding.crate


def _pairs(base: Findings, head: Findings) -> Iterator[Pair]:
    return (
        Pair(base=old, head=new) for old, new in zip(base, head, strict=False)
    )


def _pair_sites[K](
    base: OrderedMapping[K, Findings], head: OrderedMapping[K, Findings]
) -> Matches:
    empty = FrozenList[Finding]()
    return Matches(
        remaining=FrozenList(
            pair
            for key, old in base.items()
            for pair in _pairs(old, head.get(key, empty))
        ),
        unmatched=Partition(
            base=FrozenList(
                finding
                for key, old in base.items()
                for finding in old[len(head.get(key, empty)) :]
            ),
            head=FrozenList(
                finding
                for key, new in head.items()
                for finding in new[len(base.get(key, empty)) :]
            ),
        ),
    )


def _diff_matches(findings: Partition, source: SourcePair) -> Matches:
    lines = FrozenOrderedDict[int, int](_diff_lines(source))
    mapped = grouped(
        (finding for finding in findings.base if finding.line in lines),
        by=lambda finding: (
            lines.get(finding.line, 0),
            finding.rule,
            finding.message,
        ),
    )
    matched = _pair_sites(mapped, grouped(findings.head, by=_site))
    return Matches(
        remaining=matched.remaining,
        unmatched=Partition(
            base=FrozenList((
                *matched.unmatched.base,
                *(
                    finding
                    for finding in findings.base
                    if finding.line not in lines
                ),
            )),
            head=matched.unmatched.head,
        ),
    )


def _move_sites(
    findings: Findings, source: Source
) -> FrozenOrderedDict[tuple[Context, str, str], Findings]:
    return grouped(
        findings,
        by=lambda finding: (
            _context(source, finding.line),
            finding.rule,
            finding.message,
        ),
    )


def _without_keys[K](
    groups: OrderedMapping[K, Findings], *, excluded: FrozenOrderedSet[K]
) -> Iterator[Finding]:
    return (
        finding
        for key, entries in groups.items()
        if key not in excluded
        for finding in entries
    )


def _unique_moves(findings: Partition, source: SourcePair) -> Matches:
    old = _move_sites(findings.base, source.base)
    new = _move_sites(findings.head, source.head)
    before = _contexts(source.base)
    after = _contexts(source.head)
    unique = FrozenOrderedSet(
        (context, rule, message)
        for context, rule, message in old
        if before.get(context) == after.get(context) == 1
    )
    matched = _pair_sites(
        FrozenOrderedDict(
            (key, entries) for key, entries in old.items() if key in unique
        ),
        FrozenOrderedDict(
            (key, entries) for key, entries in new.items() if key in unique
        ),
    )
    return Matches(
        remaining=matched.remaining,
        unmatched=Partition(
            base=FrozenList((
                *matched.unmatched.base,
                *_without_keys(old, excluded=unique),
            )),
            head=FrozenList((
                *matched.unmatched.head,
                *_without_keys(new, excluded=unique),
            )),
        ),
    )


def _candidate(finding: Finding, source: Source) -> tuple[str, str, str]:
    return source.by_number.get(finding.line, ""), finding.rule, finding.message


def _classify(
    findings: Partition, source: SourcePair, remaining: FrozenList[Pair]
) -> Comparison:
    old = grouped(
        findings.base, by=lambda finding: _candidate(finding, source.base)
    )
    new: FrozenOrderedDict[tuple[str, str, str], Findings] = grouped(
        findings.head, by=lambda finding: _candidate(finding, source.head)
    )
    return Comparison(
        additions=FrozenList(
            finding
            for key, entries in new.items()
            if key not in old
            for finding in entries
        ),
        removals=FrozenList(
            finding
            for key, entries in old.items()
            if key not in new
            for finding in entries
        ),
        remaining=remaining,
        ambiguities=FrozenList(
            Ambiguity(base=entries, head=new.get(key, FrozenList()))
            for key, entries in old.items()
            if key in new
        ),
    )


def _compare_file(
    findings: Partition,
    before: OrderedSequence[str],
    after: OrderedSequence[str],
) -> Comparison:
    if not findings.base or not findings.head:
        return Comparison(
            additions=findings.head,
            removals=findings.base,
            remaining=FrozenList(),
            ambiguities=FrozenList(),
        )
    source = SourcePair(base=_source(before), head=_source(after))
    diff = _diff_matches(findings, source)
    if not diff.unmatched.base or not diff.unmatched.head:
        return _classify(diff.unmatched, source, diff.remaining)
    moves = _unique_moves(diff.unmatched, source)
    return _classify(
        moves.unmatched, source, FrozenList((*diff.remaining, *moves.remaining))
    )


def compare_findings(
    base: OrderedSequence[Finding],
    head: OrderedSequence[Finding],
    base_sources: Sources,
    head_sources: Sources,
    renames: OrderedMapping[str, str],
) -> Comparison:
    """Compare validated findings with one-based line numbers and old-to-new renames."""
    empty = FrozenList[Finding]()
    old = grouped(
        sorted(base, key=_order),
        by=lambda finding: renames.get(finding.path, finding.path),
    )
    new = grouped(sorted(head, key=_order), by=lambda finding: finding.path)
    files = FrozenOrderedSet((*old, *new))
    earlier = FrozenOrderedDict(
        (renames.get(path, path), lines) for path, lines in base_sources.items()
    )
    empty_source = FrozenList[str]()
    compared = FrozenList(
        _compare_file(
            Partition(base=old.get(path, empty), head=new.get(path, empty)),
            earlier.get(path, empty_source),
            head_sources.get(path, empty_source),
        )
        for path in sorted(files)
    )
    return Comparison(
        additions=FrozenList(
            finding for file in compared for finding in file.additions
        ),
        removals=FrozenList(
            finding for file in compared for finding in file.removals
        ),
        remaining=FrozenList(
            pair for file in compared for pair in file.remaining
        ),
        ambiguities=FrozenList(
            group for file in compared for group in file.ambiguities
        ),
    )


def _group(finding: Finding) -> Group:
    return finding.rule, finding.crate


def _counts(findings: Iterator[Finding]) -> Counts:
    return tally(map(_group, findings))


def _display(character: str) -> str:
    if category(character).startswith("C"):
        return f"⟨U+{ord(character):04X}⟩"
    if character.isalnum() or character in " -_.":
        return character
    return f"&#{ord(character)};"


def _cell(value: str) -> str:
    # Render controls visibly and escape Markdown syntax, including table separators.
    return "".join(map(_display, value))


def render_summary(comparison: Comparison) -> str:
    added = tally(map(_group, comparison.additions))
    removed = tally(map(_group, comparison.removals))
    remaining_base = _counts(pair.base for pair in comparison.remaining)
    remaining_head = _counts(pair.head for pair in comparison.remaining)
    ambiguous_base = _counts(
        finding for group in comparison.ambiguities for finding in group.base
    )
    ambiguous_head = _counts(
        finding for group in comparison.ambiguities for finding in group.head
    )
    columns = (
        added,
        removed,
        remaining_base,
        remaining_head,
        ambiguous_base,
        ambiguous_head,
    )
    groups = sorted(
        FrozenOrderedSet(group for column in columns for group in column)
    )
    rows = (
        f"| {_cell(rule)} | {_cell(crate)} | "
        + " | ".join(str(column.get((rule, crate), 0)) for column in columns)
        + " |\n"
        for rule, crate in groups
    )
    sizes = (sum(column.values()) for column in columns)
    totals = " | ".join(map(str, sizes))
    return f"""## Rust audit comparison

| Rule | Crate | Added | Removed | Remaining base | Remaining head | Ambiguous base | Ambiguous head |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Total** | | {totals} |
""" + "".join(rows)


def _location(finding: Finding) -> str:
    return f"{_cell(finding.path)}:{finding.line}"


def _details(findings: Findings) -> Iterator[str]:
    return (
        f"- {_location(finding)} · {_cell(finding.rule)} · {_cell(finding.message)}\n"
        for finding in findings
    )


def _ambiguous(group: Ambiguity) -> str:
    return (
        "\n#### Candidate locations\n\nBase\n\n"
        + "".join(_details(group.base))
        + "\nHead\n\n"
        + "".join(_details(group.head))
    )


def render_comparison(comparison: Comparison) -> str:
    return (
        render_summary(comparison)
        + "\n### Additions\n\n"
        + "".join(_details(comparison.additions))
        + "\n### Removals\n\n"
        + "".join(_details(comparison.removals))
        + "\n### Ambiguous moves\n"
        + "".join(map(_ambiguous, comparison.ambiguities))
    )
