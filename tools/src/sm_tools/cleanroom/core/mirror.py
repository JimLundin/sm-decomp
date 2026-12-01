import re
from collections import Counter
from dataclasses import dataclass
lazy from collections.abc import Container, Iterator, Sequence

from ordered import FrozenOrderedSet

from sm_tools.cleanroom.core.lexicon import lines, salted_hash

SINGLE_ROUTINE_LIMIT = 30
BANK_DIGITS = 2
ADDRESS_DIGITS = 4
ROUTINE_REACH = 0x2000
CLASSES = (
    "address-form",
    "address-known",
    "name",
    "enum-order",
    "ram-field",
    "single-routine",
    "entry-point",
    "route",
)
ADDRESS = re.compile(r"\$([\da-fA-F:]+)", re.ASCII)
IDENTIFIER = re.compile(r"\w+")

type Address = tuple[str, int]


@dataclass(frozen=True, slots=True)
class Finding:
    path: str
    line: int
    kind: str
    detail: str


@dataclass(frozen=True, slots=True)
class Entry:
    id: str
    line: int
    body: str


def entries(text: str) -> Iterator[Entry]:
    heading: tuple[str, int] | None = None
    body: list[str] = []
    for line_number, line in enumerate(lines(text), 1):
        if line.startswith("#"):
            if heading is not None:
                yield Entry(*heading, "\n".join(body))
            name = line.lstrip("#").strip()
            heading = (
                (name, line_number)
                if line.startswith("### ") and name.isalnum()
                else None
            )
            body.clear()
        elif heading is not None:
            body.append(line)
    if heading is not None:
        yield Entry(*heading, "\n".join(body))


def cited(text: str) -> Iterator[Address]:
    bank = None
    for match in ADDRESS.finditer(text):
        head = match[1]
        prefix, colon, offset = head.partition(":")
        if (
            colon
            and len(prefix) == BANK_DIGITS
            and len(offset) >= ADDRESS_DIGITS
        ):
            bank = prefix.upper()
            offset = offset[:4]
        elif not colon and len(head) == ADDRESS_DIGITS:
            offset = head
        else:
            continue
        if bank is not None and ":" not in offset:
            yield bank, int(offset, 16)


@dataclass(frozen=True, slots=True)
class Vocabulary:
    salt: str
    addresses: Container[int]

    def routines(self, text: str) -> Iterator[Address]:
        for bank, offset in cited(text):
            nearest = next(
                (
                    candidate
                    for candidate in range(
                        offset, max(0, offset - ROUTINE_REACH) - 1, -1
                    )
                    if salted_hash(self.salt, f"r:{bank}{candidate:04X}")
                    in self.addresses
                ),
                offset,
            )
            yield bank, nearest


@dataclass(frozen=True, slots=True)
class Function:
    path: str
    line: int
    name: str
    body: str


def check(
    spec_path: str,
    spec: str,
    decode: str,
    functions: Sequence[Function],
    vocabulary: Vocabulary,
) -> tuple[list[Finding], str, bool]:
    all_entries = list(entries(spec))
    sources = {entry.id: dict[Address, None]() for entry in all_entries}
    for entry in (*all_entries, *entries(decode)):
        if entry.id in sources:
            sources[entry.id].update(
                dict.fromkeys(vocabulary.routines(entry.body))
            )
    for line in lines(decode):
        for name in (
            FrozenOrderedSet(match[0] for match in IDENTIFIER.finditer(line))
            & sources.keys()
        ):
            sources[name].update(dict.fromkeys(vocabulary.routines(line)))
    findings = [
        Finding(
            spec_path,
            entry.line,
            "single-routine",
            f"{entry.id}: its source is one routine",
        )
        for entry in all_entries
        if len(sources[entry.id]) == 1
    ]
    single = len(findings)
    total = len(all_entries)
    unsourced = sum(not sources[entry.id] for entry in all_entries)
    share = single * 100 // total if total else 0
    tagged = 0
    mapped = 0
    for function in functions:
        first = next(
            (
                match[0]
                for match in IDENTIFIER.finditer(function.body)
                if match[0] in sources
            ),
            None,
        )
        if first is None:
            continue
        tagged += 1
        if len(sources[first]) == 1:
            mapped += 1
            findings.append(
                Finding(
                    function.path,
                    function.line,
                    "entry-point",
                    f"{function.name}: opens with {first}, whose source is one routine",
                )
            )
    summary = (
        f"mirror: {single} of {total} entries single-routine "
        f"({share} %, limit {SINGLE_ROUTINE_LIMIT} %), {unsourced} unsourced; "
        f"{mapped} of {tagged} tagged non-private functions map onto one routine\n"
    )
    return findings, summary, share > SINGLE_ROUTINE_LIMIT or mapped > 0


def report(findings: Sequence[Finding]) -> str:
    counts = Counter(finding.kind for finding in findings)
    rows = [
        f"{finding.path}:{finding.line}: {finding.kind}: {finding.detail}\n"
        for finding in findings
    ]
    return (
        "".join(rows)
        + "counts: "
        + ", ".join(f"{kind} {counts[kind]}" for kind in CLASSES)
        + "\n"
    )
