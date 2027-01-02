import re
from collections.abc import Generator
from itertools import pairwise
from re import IGNORECASE, MULTILINE
from typing import Final, NewType, assert_never, final

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
    OrderedSet,
)
from std.record import record
from std.result import Err, Ok, Result

USAGE: Final = """Require each Parameter entry's adjusted vector to depend on the value it adjusts.

--missing reads the vector file alone, so it can say only that a vector names an entry and
carries rules. The rest runs the domain's own vector test (MODEL §1 decision 16): an
adjusted vector proves its entry can be adjusted when the same case, run at the reference
rules, no longer gives the vector's answer. For each candidate vector it replaces that case
with two probes, one at a time, and runs the test on each:

- the control, a copy of the vector under another id: the test must still pass, so a failure
  of the other probe is the model's answer and not the copy's;
- the reference probe, the same copy without its owned overrides: the test must fail.

A rules table that is empty, repeats the reference values or changes something the case
doesn't reach leaves the reference probe passing, and the entry stays unproven. So a model
that ignores an adjusted value fails that entry's vector in the domain's test.

The vector test reads its vector file when it runs, through crates/vector_file, which reads the
file SM_VECTOR_FILE names in its place. The runner builds every domain's test once and runs it
whole on the committed file. Each probe is then written to a file of its own, and the same
executable runs on it. The runner builds the selected targets together, and each domain's
tests run in their own worker process.

tools/cleanroom/adjusted_rule_owners/DOMAIN.toml maps each vector-format rule subtree to
its reviewed Parameter entry owners: [owners], rule = ["Entry"]. Ownership means the
entry's declared Parameter, not a parameter consumed by a downstream behavior. A probe
removes only that entry's overrides, keeping every unrelated override fixed. Missing or
unknown ownership refuses a probe. If multiple owners of an overridden rule co-occur in
a candidate's entries, that witness is ambiguous and is refused. Separate witnesses can
prove entries that share a parameter. This proves entry adjustability, not each knob.

When linked cases inherit ordinary vectors, the same file names the reviewed exact
direct-vector test: [probe], test = "NAME". A changed selection leaves [owners] as reviewed. The committed complete suite and selected test must both pass
before any mutation. Both probes then run only that exact test: dependent assertions
cannot credit an override ignored by its ordinary vector. A selected run must complete
exactly one nonignored test with the declared name. Linked files lacking selection refuse
probing. No dependent reference, expectation or override is edited.

Usage from the repository root:
  uv run --locked --project tools run vectors [DOMAIN...]
  uv run --locked --project tools adjusted-vectors-run --owners [DOMAIN...]
  uv run --locked --project tools adjusted-vectors-run --missing [DOMAIN...]
A domain's crate is the `crate` of its [[model]] entry in docs/architecture/domains.toml, or
else its own name with dashes as underscores. In a crate of another name its vector test is the
target tests/DOMAIN_vectors.rs or tests/DOMAIN_vectors/main.rs (dashes as underscores), or else
the crate's library tests; two domains never share one target, since a probe replaces the
vector file for the whole executable.
With no DOMAIN, select every spec with a vector file and a clean crate. --owners checks only the
ownership and test selection a probe needs, and runs no test. --missing lists each Parameter
entry no vector adjusts, reading the vector files alone. Exit 1 when an entry has adjusted
vectors and none depends on its rules, or under --missing when an entry has none; 2 when a
domain can't be probed (its test doesn't build, fails as committed or fails the control); else
0. An entry no vector adjusts is listed and left to --missing."""

NAME: Final = "adjusted_vectors_run"
HELP: Final = FrozenList(
    FrozenList("-h"),
    FrozenList("--help"),
)
SWITCH: Final = re.compile(r"^- switch: *\**parameter", IGNORECASE)
PROBE_SUFFIX: Final = "-probe"
VECTOR_FILE: Final = "SM_VECTOR_FILE"
OWNERS_FOLDER: Final = "tools/cleanroom/adjusted_rule_owners"
VECTORS: Final = "scenarios/vectors"
CLEAN_CRATES: Final = "crates/clean"
DOMAINS: Final = "docs/architecture/domains.toml"
LIBTEST_FAILED: Final = 101
SUMMARY: Final = re.compile(
    r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out; finished in .+$",
    MULTILINE,
)
RUNNING: Final = re.compile(r"^running (\d+) tests?$", MULTILINE)
TEST_LINE: Final = re.compile(
    r"^test (\S+) \.\.\. (ok|FAILED|ignored).*$", MULTILINE
)

type Owners = OrderedMapping[str, FrozenOrderedSet[str]]


class CannotProbeError(Exception):
    def __init__(self, reason: str) -> None:
        super().__init__(reason)


VectorId = NewType("VectorId", str)


@final
@record
class Candidate:
    index: int
    id: VectorId
    entries: FrozenOrderedSet[str]
    rules: FrozenOrderedSet[str]


@final
@record
class Proven:
    vector: str
    shared_with: FrozenList[str]


@final
@record
class Unproven:
    pass


@final
@record
class Unadjusted:
    pass


type Verdict = Proven | Unproven | Unadjusted
type Verdicts = FrozenOrderedDict[str, Verdict]


@final
@record
class RunProbe:
    candidate: Candidate | None
    remove_rules: FrozenOrderedSet[str] | None = None


@final
@record
class Domain:
    name: str
    entries: FrozenList[str]
    text: str
    owners: FrozenOrderedDict[str, FrozenOrderedSet[str]]
    selected: str | None
    candidates: FrozenList[Candidate]
    crate: str


@final
@record
class Report:
    lines: FrozenList[str]
    unproven: int


type Asked = RunProbe | Result[Verdicts, str]


def heading_name(line: str) -> str:
    _, name, *_ = line.split()
    return name


def parameter_entries(spec: str) -> OrderedSequence[str]:
    lines = spec.splitlines()
    headings = FrozenList.of(
        number for number, line in enumerate(lines) if line.startswith("### ")
    )
    return FrozenList.of(
        heading_name(heading)
        for start, end in pairwise((*headings, len(lines)))
        for heading, *body in (lines[start:end],)
        if any(SWITCH.match(line) for line in body)
    )


def owner_problem(
    candidate: Candidate,
    *,
    rule: str,
    entries: OrderedSequence[str],
    owners: Owners,
) -> str | None:
    owner = owners.get(rule)
    if not owner or not owner <= FrozenOrderedSet.of(entries):
        return f"{candidate.id}: missing or unknown owner for {rule}"
    if len(owner & candidate.entries) > 1:
        return f"{candidate.id}: ambiguous owners for {rule}"
    return None


def check_owners(
    candidates: OrderedSequence[Candidate],
    *,
    entries: OrderedSequence[str],
    owners: Owners,
) -> Result[None, str]:
    problem = next(
        filter(
            None,
            (
                owner_problem(
                    candidate, rule=rule, entries=entries, owners=owners
                )
                for candidate in candidates
                for rule in candidate.rules
            ),
        ),
        None,
    )
    return Err(problem) if problem is not None else Ok(None)


def owned(
    candidate: Candidate,
    *,
    entry: str,
    owners: Owners,
) -> OrderedSet[str]:
    return FrozenOrderedSet.of(
        rule
        for rule in candidate.rules
        if entry in owners.get(rule, FrozenOrderedSet())
    )


def others(
    candidate: Candidate,
    *,
    entry: str,
    entries: OrderedSequence[str],
) -> OrderedSequence[str]:
    return FrozenList.of(
        other
        for other in entries
        if other != entry and other in candidate.entries
    )


def depends(
    candidate: Candidate,
    *,
    entry: str,
    owners: Owners,
) -> Generator[RunProbe, bool, Result[bool, str]]:
    removed = owned(candidate, entry=entry, owners=owners)
    fails_at_reference = bool(removed) and not (
        yield RunProbe(
            candidate=candidate, remove_rules=FrozenOrderedSet.of(removed)
        )
    )
    if fails_at_reference and not (yield RunProbe(candidate=candidate)):
        return Err(f"{candidate.id}: the test refuses a copy of it")
    return Ok(fails_at_reference)


def first_dependent(
    adjusting: OrderedSequence[Candidate],
    *,
    entry: str,
    entries: OrderedSequence[str],
    owners: Owners,
) -> Generator[RunProbe, bool, Result[Verdict, str]]:
    match adjusting:
        case [candidate, *rest]:
            found = yield from depends(candidate, entry=entry, owners=owners)
            match found:
                case Err() as failure:
                    return Err(failure.error)
                case Ok(True):
                    shared = FrozenList.of(
                        others(candidate, entry=entry, entries=entries)
                    )
                    return Ok(
                        Proven(
                            vector=candidate.id,
                            shared_with=shared,
                        )
                    )
                case _:
                    decision = yield from first_dependent(
                        FrozenList.of(rest),
                        entry=entry,
                        entries=entries,
                        owners=owners,
                    )
                    return decision
        case _:
            return Ok(Unproven())


def verdict(
    entry: str,
    *,
    candidates: OrderedSequence[Candidate],
    entries: OrderedSequence[str],
    owners: Owners,
) -> Generator[RunProbe, bool, Result[Verdict, str]]:
    def other_entry_count(candidate: Candidate) -> int:
        return len(others(candidate, entry=entry, entries=entries))

    adjusting = FrozenList.of(
        sorted(
            (c for c in candidates if entry in c.entries),
            key=other_entry_count,
        )
    )
    if not adjusting:
        return Ok(Unadjusted())
    decision = yield from first_dependent(
        adjusting, entry=entry, entries=entries, owners=owners
    )
    return decision


def entry_verdicts(
    pending: OrderedSequence[str],
    *,
    candidates: OrderedSequence[Candidate],
    entries: OrderedSequence[str],
    owners: Owners,
) -> Generator[RunProbe, bool, Result[FrozenList[tuple[str, Verdict]], str]]:
    match pending:
        case [entry, *rest]:
            found = yield from verdict(
                entry, candidates=candidates, entries=entries, owners=owners
            )
            match found:
                case Ok(value):
                    later = yield from entry_verdicts(
                        FrozenList.of(rest),
                        candidates=candidates,
                        entries=entries,
                        owners=owners,
                    )
                    match later:
                        case Ok(tail):
                            return Ok(FrozenList((entry, value), *tail))
                        case Err(message):
                            return Err(message)
                        case _:
                            assert_never(later)
                case Err(message):
                    return Err(message)
                case _:
                    assert_never(found)
        case _:
            return Ok(FrozenList())


def proved(
    candidates: OrderedSequence[Candidate],
    *,
    entries: OrderedSequence[str],
    owners: Owners,
) -> Generator[RunProbe, bool, Result[Verdicts, str]]:
    if not (yield RunProbe(candidate=None)):
        return Err("the probed test fails on the committed vectors")
    match check_owners(candidates, entries=entries, owners=owners):
        case Err() as failure:
            return Err(failure.error)
        case _:
            found = yield from entry_verdicts(
                entries, candidates=candidates, entries=entries, owners=owners
            )
            match found:
                case Ok(pairs):
                    return Ok(FrozenOrderedDict(source=pairs))
                case Err(message):
                    return Err(message)
                case _:
                    assert_never(found)


def questions(
    candidates: OrderedSequence[Candidate],
    *,
    entries: OrderedSequence[str],
    owners: Owners,
) -> Generator[Asked, bool]:
    yield (yield from proved(candidates, entries=entries, owners=owners))


@final
@record
class SuiteCounts:
    status: str
    passed: int
    failed: int
    ignored: int
    measured: int


def suite_counts(printed: str) -> Result[SuiteCounts, str]:
    summaries = FrozenList.of(SUMMARY.finditer(printed))
    running = FrozenList.of(RUNNING.finditer(printed))
    if len(summaries) != 1 or len(running) != 1:
        return Err("the runner did not complete exactly one test suite")
    [summary], [started] = summaries, running
    passed, failed, ignored, measured = (
        int(summary.group(group)) for group in range(2, 6)
    )
    total = passed + failed + ignored + measured
    if passed + failed == 0 or int(started.group(1)) != total:
        return Err(
            "the runner did not execute a nonempty consistent test suite"
        )
    return Ok(
        SuiteCounts(
            status=summary.group(1),
            passed=passed,
            failed=failed,
            ignored=ignored,
            measured=measured,
        )
    )


def ran_alone(printed: str, *, counts: SuiteCounts, selected: str) -> bool:
    names = FrozenList.of(
        (found.group(1), found.group(2))
        for found in TEST_LINE.finditer(printed)
    )
    verdict = "ok" if counts.status == "ok" else "FAILED"
    alone = FrozenList((selected, verdict))
    return not (
        counts.passed + counts.failed != 1
        or counts.ignored
        or counts.measured
        or names != alone
    )


def completion(
    counts: SuiteCounts,
    *,
    returncode: int,
    failure_code: int,
) -> Result[bool, str]:
    passed = counts.status == "ok" and counts.failed == 0 and returncode == 0
    failed = (
        counts.status == "FAILED"
        and counts.failed > 0
        and returncode == failure_code
    )
    if passed == failed:
        return Err("test completion and process status disagree")
    return Ok(passed)


def completed_test(
    output: bytes,
    *,
    returncode: int,
    failure_code: int,
    selected: str | None = None,
) -> Result[bool, str]:
    printed = output.decode("utf-8", errors="replace")
    match counts_or_error := suite_counts(printed):
        case Ok(counts):
            if selected is not None and not ran_alone(
                printed, counts=counts, selected=selected
            ):
                return Err(
                    "the exact selected direct-vector test did not execute alone"
                )
            return completion(
                counts, returncode=returncode, failure_code=failure_code
            )
        case Err(message):
            return Err(message)
        case _:
            assert_never(counts_or_error)


def test_command(executable: str, *, selection: str | None) -> FrozenList[str]:
    exact = (selection, "--exact") if selection is not None else ()
    return FrozenList(executable, *exact)


def without_vector_file(
    environment: OrderedMapping[str, str],
) -> OrderedMapping[str, str]:
    return FrozenOrderedDict.of_pairs(
        (key, value) for key, value in environment.items() if key != VECTOR_FILE
    )


def verdict_line(entry: str, *, domain_name: str, verdict: Verdict) -> str:
    match verdict:
        case Unadjusted():
            return f"adjusted: {domain_name}: {entry} has no adjusted vector"
        case Unproven():
            return f"adjusted: {domain_name}: no named vector depends on {entry}'s owned rule overrides"
        case Proven(vector=vector, shared_with=()):
            return f"adjusted: {domain_name}: {entry} depends on its rules in {vector}"
        case Proven(vector=vector, shared_with=shared_with):
            return f"adjusted: {domain_name}: {entry} depends on its rules in {vector}, which also names {', '.join(shared_with)}"
        case _:
            assert_never(verdict)


def report(
    domain_name: str,
    *,
    verdicts: OrderedMapping[str, Verdict],
) -> Report:
    proven = sum(
        1 for verdict in verdicts.values() if isinstance(verdict, Proven)
    )
    unproven = sum(
        1 for verdict in verdicts.values() if isinstance(verdict, Unproven)
    )
    lines = FrozenList(
        *(
            verdict_line(entry, domain_name=domain_name, verdict=verdict)
            for entry, verdict in verdicts.items()
        ),
        f"adjusted: {domain_name}: {proven} of {len(verdicts)} Parameter entries have a vector that fails when its owned overrides are removed",
    )
    return Report(lines=lines, unproven=unproven)


def owners_line(name: str) -> str:
    return f"adjusted: {name}: every adjusted vector's overrides have a reviewed owner"


def missing(
    name: str,
    *,
    spec: str,
    candidates: OrderedSequence[Candidate],
) -> Report:
    entries = parameter_entries(spec)
    adjusted = FrozenOrderedSet.of(
        entry for candidate in candidates for entry in candidate.entries
    )
    without = FrozenList.of(entry for entry in entries if entry not in adjusted)
    lines = FrozenList(
        *(
            f"adjusted: {name}: {entry} has no adjusted vector"
            for entry in without
        ),
        (
            f"adjusted: {name}: {len(entries) - len(without)} of {len(entries)} Parameter entries have an adjusted vector"
        ),
    )
    return Report(lines=lines, unproven=len(without))
