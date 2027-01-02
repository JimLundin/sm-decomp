from difflib import SequenceMatcher
from functools import partial
from pathlib import PurePosixPath
from typing import Final, NamedTuple, final
from unicodedata import category
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.consumers import grouped, tallied
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSequence, OrderedSet

CONTEXT_RADIUS: Final = 2


@final
@record
class Finding:
    path: PurePosixPath
    line: int
    message: str
    rule: str
    crate: str


type Sources = OrderedMapping[PurePosixPath, FrozenList[str]]
type Findings = FrozenList[Finding]


@final
class Context(NamedTuple):
    above: FrozenList[str]
    text: str
    below: FrozenList[str]


@final
class Site(NamedTuple):
    line: int
    rule: str
    message: str


@final
class FindingOrder(NamedTuple):
    path: PurePosixPath
    site: Site
    crate: str


@final
class MoveKey(NamedTuple):
    context: Context
    rule: str
    message: str


@final
class Candidate(NamedTuple):
    text: str
    rule: str
    message: str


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
        lines=FrozenList.of(lines),
        by_number=FrozenOrderedDict(source=enumerate(lines, 1)),
    )


def _context(source: Source, line: int) -> Context:
    lines = source.lines
    index = line - 1
    return Context(
        above=FrozenList.of(lines[max(0, index - CONTEXT_RADIUS) : index]),
        text=source.by_number.get(line, ""),
        below=FrozenList.of(lines[line : line + CONTEXT_RADIUS]),
    )


def _contexts(source: Source) -> CountedContexts:
    return tallied().reduced(
        _context(source, line) for line in source.by_number
    )


def _contains_identifier(lines: OrderedSequence[str]) -> bool:
    return any(character.isalnum() for line in lines for character in line)


def _confirmed_line(
    source: SourcePair,
    base_line: int,
    *,
    head_line: int,
    context_counts: tuple[CountedContexts, CountedContexts],
    line_counts: tuple[OrderedMapping[str, int], OrderedMapping[str, int]],
) -> bool:
    base_count, head_count = line_counts
    base_contexts, head_contexts = context_counts
    before = _context(source.base, base_line)
    after = _context(source.head, head_line)
    unique_context = (
        before == after
        and base_contexts.get(before) == head_contexts.get(after) == 1
    )
    shared_neighbor = (
        before.above == after.above and _contains_identifier(before.above)
    ) or (before.below == after.below and _contains_identifier(before.below))
    unique_line = (
        base_count.get(before.text) == head_count.get(before.text) == 1
    )
    return unique_context or (shared_neighbor and unique_line)


def _equal_prefix(
    before: Iterator[str],
    after: Iterator[str],
    *,
    size: int,
) -> int:
    return next(
        (index for index, line in enumerate(before) if line != next(after)),
        size,
    )


def _single_insertion(
    before: OrderedSequence[str],
    after: OrderedSequence[str],
) -> Iterator[tuple[int, int]] | None:
    size = len(before)
    shift = len(after) - size
    if shift <= 0:
        return None
    prefix = _equal_prefix(iter(before), iter(after), size=size)
    suffix = _equal_prefix(reversed(before), reversed(after), size=size)
    if prefix + suffix != size:
        return None
    return (
        (line, line if line <= prefix else line + shift)
        for line in range(1, size + 1)
    )


def _contained_file(source: SourcePair) -> Iterator[tuple[int, int]] | None:
    before, after = source.base.lines, source.head.lines
    if len(before) > len(after):
        found = _contained_file(SourcePair(base=source.head, head=source.base))
        return ((new, old) for old, new in found) if found is not None else None
    insertion = _single_insertion(before, after)
    if insertion is not None:
        return insertion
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
    blocks = SequenceMatcher(None, before, after).get_matching_blocks()
    context_counts = (_contexts(source.base), _contexts(source.head))
    line_counts = (tallied().reduced(before), tallied().reduced(after))
    for old, new, size in blocks:
        for offset in range(1, size + 1):
            if _confirmed_line(
                source,
                old + offset,
                head_line=new + offset,
                context_counts=context_counts,
                line_counts=line_counts,
            ):
                yield old + offset, new + offset


def _site(finding: Finding) -> Site:
    return Site(line=finding.line, rule=finding.rule, message=finding.message)


def _order(finding: Finding) -> FindingOrder:
    return FindingOrder(
        path=finding.path, site=_site(finding), crate=finding.crate
    )


def _pairs(
    base: OrderedSequence[Finding],
    head: OrderedSequence[Finding],
) -> Iterator[Pair]:
    head_by_occurrence = FrozenOrderedDict(source=enumerate(head))
    return (
        Pair(base=old, head=new)
        for occurrence, old in enumerate(base)
        if (new := head_by_occurrence.get(occurrence)) is not None
    )


def _pair_sites[K](
    base: OrderedMapping[K, Findings],
    head: OrderedMapping[K, Findings],
) -> Matches:
    empty = FrozenList[Finding]()
    return Matches(
        remaining=FrozenList.of(
            pair
            for key, old in base.items()
            for pair in _pairs(old, head.get(key, empty))
        ),
        unmatched=Partition(
            base=FrozenList.of(
                finding
                for key, old in base.items()
                for finding in old[len(head.get(key, empty)) :]
            ),
            head=FrozenList.of(
                finding
                for key, new in head.items()
                for finding in new[len(base.get(key, empty)) :]
            ),
        ),
    )


def _diff_matches(findings: Partition, source: SourcePair) -> Matches:
    lines = FrozenOrderedDict[int, int](source=_diff_lines(source))

    def mapped_site(finding: Finding) -> Site:
        return Site(
            line=lines.get(finding.line, 0),
            rule=finding.rule,
            message=finding.message,
        )

    mapped = grouped(by=mapped_site).reduced(
        finding for finding in findings.base if finding.line in lines
    )
    matched = _pair_sites(mapped, grouped(by=_site).reduced(findings.head))
    return Matches(
        remaining=matched.remaining,
        unmatched=Partition(
            base=FrozenList(
                *matched.unmatched.base,
                *(
                    finding
                    for finding in findings.base
                    if finding.line not in lines
                ),
            ),
            head=matched.unmatched.head,
        ),
    )


def _move_sites(
    findings: OrderedSequence[Finding],
    source: Source,
) -> FrozenOrderedDict[MoveKey, Findings]:
    def move_key(finding: Finding) -> MoveKey:
        return MoveKey(
            context=_context(source, finding.line),
            rule=finding.rule,
            message=finding.message,
        )

    return grouped(by=move_key).reduced(findings)


def _without_keys[K](
    groups: OrderedMapping[K, Findings],
    *,
    excluded: OrderedSet[K],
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
    unique = FrozenOrderedSet.of(
        key
        for key in old
        if before.get(key.context) == after.get(key.context) == 1
    )
    matched = _pair_sites(
        FrozenOrderedDict.of_pairs(
            (key, entries) for key, entries in old.items() if key in unique
        ),
        FrozenOrderedDict.of_pairs(
            (key, entries) for key, entries in new.items() if key in unique
        ),
    )
    return Matches(
        remaining=matched.remaining,
        unmatched=Partition(
            base=FrozenList(
                *matched.unmatched.base,
                *_without_keys(old, excluded=unique),
            ),
            head=FrozenList(
                *matched.unmatched.head,
                *_without_keys(new, excluded=unique),
            ),
        ),
    )


def _candidate(finding: Finding, source: Source) -> Candidate:
    return Candidate(
        text=source.by_number.get(finding.line, ""),
        rule=finding.rule,
        message=finding.message,
    )


def _classify(
    findings: Partition,
    source: SourcePair,
    *,
    remaining: OrderedSequence[Pair],
) -> Comparison:
    old = grouped(by=partial(_candidate, source=source.base)).reduced(
        findings.base
    )
    new = grouped(by=partial(_candidate, source=source.head)).reduced(
        findings.head
    )
    return Comparison(
        additions=FrozenList.of(
            finding
            for key, entries in new.items()
            if key not in old
            for finding in entries
        ),
        removals=FrozenList.of(
            finding
            for key, entries in old.items()
            if key not in new
            for finding in entries
        ),
        remaining=FrozenList.of(remaining),
        ambiguities=FrozenList.of(
            Ambiguity(base=entries, head=new.get(key, FrozenList()))
            for key, entries in old.items()
            if key in new
        ),
    )


def _compare_file(
    findings: Partition,
    before: OrderedSequence[str],
    *,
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
        return _classify(diff.unmatched, source, remaining=diff.remaining)
    moves = _unique_moves(diff.unmatched, source)
    return _classify(
        moves.unmatched,
        source,
        remaining=FrozenList(*diff.remaining, *moves.remaining),
    )


def _finding_path(finding: Finding) -> PurePosixPath:
    return finding.path


def compare_findings(
    base: OrderedSequence[Finding],
    head: OrderedSequence[Finding],
    *,
    base_sources: Sources,
    head_sources: Sources,
    renames: OrderedMapping[PurePosixPath, PurePosixPath],
) -> Comparison:
    def head_path(finding: Finding) -> PurePosixPath:
        return renames.get(finding.path, finding.path)

    empty = FrozenList[Finding]()
    old = grouped(by=head_path).reduced(sorted(base, key=_order))
    new = grouped(by=_finding_path).reduced(sorted(head, key=_order))
    files = FrozenOrderedSet(*old, *new)
    earlier = FrozenOrderedDict.of_pairs(
        (renames.get(path, path), lines) for path, lines in base_sources.items()
    )
    empty_source = FrozenList[str]()
    compared = FrozenList.of(
        _compare_file(
            Partition(base=old.get(path, empty), head=new.get(path, empty)),
            earlier.get(path, empty_source),
            after=head_sources.get(path, empty_source),
        )
        for path in sorted(files)
    )
    return Comparison(
        additions=FrozenList.of(
            finding for file in compared for finding in file.additions
        ),
        removals=FrozenList.of(
            finding for file in compared for finding in file.removals
        ),
        remaining=FrozenList.of(
            pair for file in compared for pair in file.remaining
        ),
        ambiguities=FrozenList.of(
            group for file in compared for group in file.ambiguities
        ),
    )


def _group(finding: Finding) -> Group:
    return finding.rule, finding.crate


def _counts(findings: Iterator[Finding]) -> Counts:
    return tallied().reduced(map(_group, findings))


def _display(character: str) -> str:
    if category(character).startswith("C"):
        return f"⟨U+{ord(character):04X}⟩"
    if character.isalnum() or character in " -_.":
        return character
    return f"&#{ord(character)};"


def _cell(value: str) -> str:
    return "".join(map(_display, value))


def render_summary(comparison: Comparison) -> str:
    added = tallied().reduced(map(_group, comparison.additions))
    removed = tallied().reduced(map(_group, comparison.removals))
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
        FrozenOrderedSet.of(group for column in columns for group in column)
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
    return f"{_cell(finding.path.as_posix())}:{finding.line}"


def _details(findings: OrderedSequence[Finding]) -> Iterator[str]:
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
