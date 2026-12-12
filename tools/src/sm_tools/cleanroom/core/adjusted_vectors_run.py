import re
from collections.abc import Mapping, Sequence
from dataclasses import dataclass

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

USAGE = """Require each Parameter entry's adjusted vector to depend on the value it adjusts.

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

NAME = "adjusted_vectors_run"
HELP = FrozenList((FrozenList(("-h",)), FrozenList(("--help",))))
SWITCH = re.compile(r"^- switch: *\**parameter", re.IGNORECASE)
PROBE_SUFFIX = "-probe"
VECTOR_FILE = "SM_VECTOR_FILE"
OWNERS_FOLDER = "tools/cleanroom/adjusted_rule_owners"
SPECS = "docs/behaviours"
VECTORS = "scenarios/vectors"
CLEAN_CRATES = "crates/clean"
DOMAINS = "docs/architecture/domains.toml"
LIBTEST_FAILED = 101
SUMMARY = re.compile(
    r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out; finished in .+$",
    re.MULTILINE,
)
RUNNING = re.compile(r"^running (\d+) tests?$", re.MULTILINE)
TEST_LINE = re.compile(
    r"^test (\S+) \.\.\. (ok|FAILED|ignored).*$", re.MULTILINE
)

type Owners = Mapping[str, FrozenOrderedSet[str]]


class CannotProbeError(Exception):
    def __init__(self, reason: str) -> None:
        super().__init__(reason)


@dataclass(frozen=True, slots=True)
class Candidate:
    index: int
    id: str
    entries: FrozenOrderedSet[str]
    rules: FrozenOrderedSet[str]


@dataclass(frozen=True, slots=True)
class Proven:
    vector: str
    shared_with: FrozenList[str]


@dataclass(frozen=True, slots=True)
class Unproven:
    pass


@dataclass(frozen=True, slots=True)
class Unadjusted:
    pass


type Verdict = Proven | Unproven | Unadjusted
type Verdicts = FrozenOrderedDict[str, Verdict]


@dataclass(frozen=True, slots=True)
class RunProbe:
    candidate: Candidate | None
    remove_rules: FrozenOrderedSet[str] | None = None


@dataclass(frozen=True, slots=True)
class Domain:
    name: str
    entries: FrozenList[str]
    text: str
    owners: Owners
    selected: str | None
    candidates: FrozenList[Candidate]
    crate: str


@dataclass(frozen=True, slots=True)
class Report:
    lines: FrozenList[str]
    unproven: int


class UnansweredProbeError(Exception):
    def __init__(self, request: RunProbe) -> None:
        super().__init__()
        self.request: RunProbe = request


def parameter_entries(spec: str) -> FrozenList[str]:
    found: list[str] = []
    entry = ""
    for line in spec.splitlines():
        if line.startswith("### "):
            _, entry, *_ = line.split()
        elif entry and SWITCH.match(line):
            found.append(entry)
            entry = ""
    return FrozenList(found)


def check_owners(
    candidates: Sequence[Candidate], entries: Sequence[str], owners: Owners
) -> None:
    for candidate in candidates:
        for rule in candidate.rules:
            owner = owners.get(rule)
            if not owner or not owner <= FrozenOrderedSet(entries):
                message = f"{candidate.id}: missing or unknown owner for {rule}"
                raise CannotProbeError(message)
            if len(owner & candidate.entries) > 1:
                message = f"{candidate.id}: ambiguous owners for {rule}"
                raise CannotProbeError(message)


def owned(
    candidate: Candidate, entry: str, owners: Owners
) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        rule
        for rule in candidate.rules
        if entry in owners.get(rule, FrozenOrderedSet())
    )


class Proof:
    def __init__(
        self,
        candidates: Sequence[Candidate],
        entries: Sequence[str],
        owners: Owners,
        answers: Sequence[bool],
    ) -> None:
        self.candidates: Sequence[Candidate] = candidates
        self.entries: FrozenList[str] = FrozenList(entries)
        self.owners: Owners = owners
        self.answers: FrozenList[bool] = FrozenList(answers)
        self.asked: int = 0
        self.depending: dict[tuple[str, str], bool] = {}

    def run(self, request: RunProbe) -> bool:
        pending = self.answers[self.asked : self.asked + 1]
        if not pending:
            raise UnansweredProbeError(request)
        self.asked += 1
        (answer,) = pending
        return answer

    def depends(self, candidate: Candidate, entry: str) -> bool:
        removed = owned(candidate, entry, self.owners)
        return bool(removed) and self.remembered(candidate, entry, removed)

    def remembered(
        self, candidate: Candidate, entry: str, removed: FrozenOrderedSet[str]
    ) -> bool:
        key = (candidate.id, entry)
        if key not in self.depending:
            self.depending.update({key: self.measured(candidate, removed)})
        return self.depending.get(key, False)

    def measured(
        self, candidate: Candidate, removed: FrozenOrderedSet[str]
    ) -> bool:
        fails_at_reference = not self.run(RunProbe(candidate, removed))
        if fails_at_reference and not self.run(RunProbe(candidate)):
            message = f"{candidate.id}: the test refuses a copy of it"
            raise CannotProbeError(message)
        return fails_at_reference

    def others(self, candidate: Candidate, entry: str) -> FrozenList[str]:
        return FrozenList(
            other
            for other in self.entries
            if other != entry and other in candidate.entries
        )

    def verdict(
        self, entry: str, adjusting_candidates: Sequence[Candidate]
    ) -> Verdict:
        adjusting = sorted(
            (c for c in adjusting_candidates if entry in c.entries),
            key=lambda c: len(self.others(c, entry)),
        )
        if not adjusting:
            return Unadjusted()
        return next(
            (
                Proven(c.id, self.others(c, entry))
                for c in adjusting
                if self.depends(c, entry)
            ),
            Unproven(),
        )

    def verdicts(self) -> Verdicts:
        if not self.run(RunProbe(None)):
            message = "the probed test fails on the committed vectors"
            raise CannotProbeError(message)
        check_owners(self.candidates, self.entries, self.owners)
        return FrozenOrderedDict(
            (entry, self.verdict(entry, self.candidates))
            for entry in self.entries
        )


def step(
    candidates: Sequence[Candidate],
    entries: Sequence[str],
    owners: Owners,
    answers: Sequence[bool],
) -> RunProbe | Verdicts:
    try:
        return Proof(candidates, entries, owners, answers).verdicts()
    except UnansweredProbeError as pending:
        return pending.request


@dataclass(frozen=True, slots=True)
class SuiteCounts:
    status: str
    passed: int
    failed: int
    ignored: int
    measured: int


def suite_counts(printed: str) -> SuiteCounts:
    summaries = FrozenList(SUMMARY.finditer(printed))
    running = FrozenList(RUNNING.finditer(printed))
    if len(summaries) != 1 or len(running) != 1:
        message = "the runner did not complete exactly one test suite"
        raise CannotProbeError(message)
    (summary,), (started,) = summaries, running
    passed, failed, ignored, measured = (
        int(summary.group(group)) for group in range(2, 6)
    )
    total = passed + failed + ignored + measured
    if passed + failed == 0 or int(started.group(1)) != total:
        message = "the runner did not execute a nonempty consistent test suite"
        raise CannotProbeError(message)
    return SuiteCounts(summary.group(1), passed, failed, ignored, measured)


def check_alone(printed: str, counts: SuiteCounts, selected: str) -> None:
    names = FrozenList(
        (found.group(1), found.group(2))
        for found in TEST_LINE.finditer(printed)
    )
    verdict = "ok" if counts.status == "ok" else "FAILED"
    alone = FrozenList(((selected, verdict),))
    if (
        counts.passed + counts.failed != 1
        or counts.ignored
        or counts.measured
        or names != alone
    ):
        message = "the exact selected direct-vector test did not execute alone"
        raise CannotProbeError(message)


def completed_test(
    output: bytes,
    returncode: int,
    failure_code: int,
    selected: str | None = None,
) -> bool:
    printed = output.decode("utf-8", errors="replace")
    counts = suite_counts(printed)
    if selected is not None:
        check_alone(printed, counts, selected)
    passed = counts.status == "ok" and counts.failed == 0 and returncode == 0
    failed = (
        counts.status == "FAILED"
        and counts.failed > 0
        and returncode == failure_code
    )
    if passed == failed:
        message = "test completion and process status disagree"
        raise CannotProbeError(message)
    return passed


def test_command(executable: str, selection: str | None) -> FrozenList[str]:
    exact = (selection, "--exact") if selection is not None else ()
    return FrozenList((executable, *exact))


def without_vector_file(
    environment: Mapping[str, str],
) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (key, value) for key, value in environment.items() if key != VECTOR_FILE
    )


def report(domain_name: str, verdicts: Mapping[str, Verdict]) -> Report:
    lines: list[str] = []
    for entry, verdict in verdicts.items():
        match verdict:
            case Unadjusted():
                lines.append(
                    f"adjusted: {domain_name}: {entry} has no adjusted vector"
                )
            case Unproven():
                lines.append(
                    f"adjusted: {domain_name}: no named vector depends on {entry}'s owned rule overrides"
                )
            case Proven(vector, ()):
                lines.append(
                    f"adjusted: {domain_name}: {entry} depends on its rules in {vector}"
                )
            case Proven(vector, shared_with):
                lines.append(
                    f"adjusted: {domain_name}: {entry} depends on its rules in {vector}, which also names {', '.join(shared_with)}"
                )
    proven = sum(
        1 for verdict in verdicts.values() if isinstance(verdict, Proven)
    )
    lines.append(
        f"adjusted: {domain_name}: {proven} of {len(verdicts)} Parameter entries have a vector that fails when its owned overrides are removed"
    )
    unproven = sum(
        1 for verdict in verdicts.values() if isinstance(verdict, Unproven)
    )
    return Report(FrozenList(lines), unproven)


def owners_line(name: str) -> str:
    return f"adjusted: {name}: every adjusted vector's overrides have a reviewed owner"


def missing(name: str, spec: str, candidates: Sequence[Candidate]) -> Report:
    entries = parameter_entries(spec)
    adjusted = FrozenOrderedSet(
        entry for candidate in candidates for entry in candidate.entries
    )
    without = FrozenList(entry for entry in entries if entry not in adjusted)
    lines = FrozenList((
        *(
            f"adjusted: {name}: {entry} has no adjusted vector"
            for entry in without
        ),
        (
            f"adjusted: {name}: {len(entries) - len(without)} of {len(entries)} Parameter entries have an adjusted vector"
        ),
    ))
    return Report(lines, len(without))
