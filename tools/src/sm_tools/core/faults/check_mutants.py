import re
from hashlib import sha256
from itertools import accumulate, islice
from json import dumps
from pathlib import PurePath, PurePosixPath
from re import MULTILINE, Pattern, escape
from typing import Final, NewType, final
lazy from collections.abc import Iterable, Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
    OrderedSet,
)
from std.consumers import grouped
from std.record import record
from std.result import Err, Ok, Result, collected

from sm_tools.core.ci.replay_data import LOCK
from sm_tools.core.ci.replay_selection import compare, played_window, sources
from sm_tools.core.engine_runner import timing
lazy from sm_tools.core.repository.data import BaselineCase, IndexCase

PLAYED_RUNNER: Final = "crates/verify/src/replay/played.rs"
PLAYED_RUNNER_OWNERS: Final = PurePosixPath(PLAYED_RUNNER).with_suffix("")
PRODUCTION: Final = PurePosixPath("crates/game/src/production")
EXACT: Final = PurePosixPath("crates/game/src/exact")
CONTENT: Final = PurePosixPath("crates/game/src/content")
ADAPTERS: Final = FrozenOrderedSet(
    PurePosixPath("crates/game/src/production.rs"),
    CONTENT.with_suffix(".rs"),
    PurePosixPath(PLAYED_RUNNER),
)
OWNER_FOLDERS: Final = FrozenList(
    PRODUCTION,
    EXACT,
    CONTENT,
    PLAYED_RUNNER_OWNERS,
)
OUTSIDE: Final = (
    "fault source is outside game's frame runner, production, exact or content code, "
    "or verify's played runner"
)
NOT_RUST: Final = "fault source must be Rust"
UNWITNESSED: Final = (
    "fault must witness its responsibility in a reviewed Pass case"
)
MANIFEST: Final = "tools/mutants.toml"
SELECTABLE: Final = "target/selectable-faults"
DOMAINS: Final = "docs/architecture/domains.toml"
DETECTIONS: Final = FrozenList(
    "difference",
    "data-failure",
    "checkpoint-failure",
)
RUST_PANIC: Final = 101
REPORTED_EXITS: Final = FrozenList(0, 1)
CHANGED_INPUTS: Final = "worktree inputs changed; coordinator must reconcile"
CATALOGUE_ENTRY: Final = re.compile(r"###\s*([^\W\d_]\w*)")
FENCE: Final = "```"
SECONDS: Final = r" seconds=\d+\.\d{6}\n"
INPUT_CHECK: Final = rf"(?:TIMING input-check{SECONDS})?"
COMPILATION: Final = rf"(?:TIMING compilation{SECONDS})?"


SourceKey = NewType("SourceKey", str)


@final
@record
class Fault:
    name: str
    responsibility: str
    file: SourceKey
    before: str
    after: str
    case: str
    rule: str | None = None


@final
@record
class Manifest:
    faults: FrozenList[Fault]
    callers: FrozenOrderedDict[SourceKey, FrozenList[str]]

    def select(
        self,
        *,
        case: str | None = None,
        name: str | None = None,
    ) -> OrderedMapping[int, Fault]:
        return FrozenOrderedDict.of_pairs(
            (number, fault)
            for number, fault in enumerate(self.faults, 1)
            if (case is None or fault.case == case)
            and (name is None or fault.name == name)
        )


def witness(entry: Fault) -> str:
    return entry.case


def scenarios(
    cases: Iterable[IndexCase],
    *,
    faults: OrderedSequence[Fault],
    query: str,
) -> Iterator[str]:
    by_case = grouped(by=witness).reduced(faults)
    indexed: FrozenOrderedDict[str, FrozenList[str]] = (
        FrozenOrderedDict.of_pairs((case.id, case.rules) for case in cases)
    )
    windows = (case for case in by_case if played_window(case))
    for case in (*indexed, *windows):
        assigned = by_case.get(case, ())
        terms = (
            case,
            *indexed.get(case, ()),
            *(fault.name for fault in assigned),
            *(fault.rule for fault in assigned if fault.rule),
        )
        if not any(query in term for term in terms):
            continue
        names = ", ".join(fault.name for fault in assigned)
        command = case if case in indexed else f"run played --diagnostic {case}"
        yield f"{command}\t{names or 'no assigned faults'}"


@final
@record
class ReplayCase:
    responsibilities: FrozenList[str]
    rules: FrozenList[str]


@final
@record
class Coverage:
    cases: FrozenOrderedDict[str, ReplayCase]
    supported: FrozenOrderedSet[str]
    rules: FrozenList[str]


@final
@record
class Receipt:
    canonical: str
    status: str
    passed: bool
    location: str = ""

    @property
    def digest(self) -> str:
        return sha256(self.canonical.encode()).hexdigest()


@final
@record
class Replay:
    status: int
    receipt: Receipt | None
    seconds: float = 0.0
    diagnostics: FrozenList[str] = FrozenList()


@final
@record
class Fenced:
    line: str
    fences: int


@final
@record
class Logged[V]:
    value: V
    lines: FrozenList[str]


@final
@record
class CatalogueEntry:
    path: PurePosixPath
    rule: str


def source_path(source: str) -> Result[PurePosixPath, ValueError]:
    relative = PurePosixPath(source)
    if relative.is_absolute() or ".." in relative.parts:
        return Err(
            ValueError("fault source must be relative without traversal")
        )
    return owned_source(relative, adapters=ADAPTERS, folders=OWNER_FOLDERS)


def owned_source[P: PurePath](
    path: P,
    *,
    adapters: OrderedSet[P],
    folders: OrderedSequence[PurePath],
) -> Result[P, ValueError]:
    owned = path in adapters or any(
        path.is_relative_to(folder) for folder in folders
    )
    match (owned, path.suffix):
        case (True, ".rs"):
            return Ok(path)
        case (True, _):
            return Err(ValueError(NOT_RUST))
        case _:
            return Err(ValueError(OUTSIDE))


def caller_file(
    file: SourceKey,
    *,
    functions: OrderedSequence[str],
) -> Result[PurePosixPath, ValueError]:
    if len(functions) != len(FrozenOrderedSet.of(functions)):
        return Err(
            ValueError(f"{file}: runtime callers must name distinct functions")
        )
    return source_path(file)


def manifest(
    roster: OrderedSequence[Fault],
    *,
    callers: OrderedMapping[SourceKey, FrozenList[str]],
) -> Result[Manifest, ValueError]:
    names = FrozenOrderedSet.of(entry.name for entry in roster)
    if "" in names or len(names) != len(roster):
        return Err(ValueError("fault names must be unique and nonempty"))
    match failure := collected(
        caller_file(file, functions=functions)
        for file, functions in callers.items()
    ):
        case Ok():
            return Ok(
                Manifest(
                    faults=FrozenList.of(roster),
                    callers=FrozenOrderedDict.of_pairs(
                        (file, FrozenList.of(functions))
                        for file, functions in callers.items()
                    ),
                )
            )
        case _:
            return Err(failure.error)


def catalogue_entries(spec: str) -> Iterator[str]:
    lines = (line.strip() for line in spec.splitlines())
    fenced = accumulate(
        lines,
        after_fences,
        initial=Fenced(line="", fences=0),
    )
    return (
        entry.group(1)
        for each in islice(fenced, 1, None)
        if outside_fences(each)
        if (entry := CATALOGUE_ENTRY.fullmatch(each.line))
    )


def after_fences(seen: Fenced, line: str) -> Fenced:
    return Fenced(
        line=line, fences=seen.fences + int(seen.line.startswith(FENCE))
    )


def outside_fences(fenced: Fenced) -> bool:
    return not fenced.line.startswith(FENCE) and not fenced.fences % 2


def catalogue_rules(
    specs: Iterable[tuple[PurePosixPath, str]],
) -> Result[FrozenList[str], ValueError]:
    entries = FrozenList.of(
        CatalogueEntry(path=path, rule=f"{path.stem}/{name}")
        for path, spec in specs
        for name in catalogue_entries(spec)
    )
    indexed = FrozenList.of(enumerate(entries))
    first = FrozenOrderedDict.of_pairs(
        (entry.rule, index) for index, entry in reversed(indexed)
    )
    match next(
        (
            entry
            for index, entry in enumerate(entries)
            if first.get(entry.rule) != index
        ),
        None,
    ):
        case CatalogueEntry(path=path, rule=rule):
            return Err(ValueError(f"{path}: duplicate catalogue entry {rule}"))
        case _:
            rules = FrozenList.of(sorted(entry.rule for entry in entries))
            return Ok(rules)


def coverage(
    index: OrderedSequence[IndexCase],
    *,
    baseline: Iterable[BaselineCase],
    rules: OrderedSequence[str],
) -> Coverage:
    cases: FrozenOrderedDict[str, ReplayCase] = FrozenOrderedDict.of_pairs(
        (
            case.id,
            ReplayCase(
                responsibilities=FrozenList.of(case.responsibilities),
                rules=FrozenList.of(case.rules),
            ),
        )
        for case in index
    )
    supported: FrozenOrderedSet[str] = FrozenOrderedSet.of(
        case.id for case in baseline if case.status == "pass"
    )
    return Coverage(
        cases=cases, supported=supported, rules=FrozenList.of(rules)
    )


def case_of(known: Coverage, *, case_id: str) -> Result[ReplayCase, ValueError]:
    match known.cases.get(case_id):
        case ReplayCase() as case:
            return Ok(case)
        case _:
            return Err(ValueError(f"case {case_id} is not in the replay index"))


def required_owners(
    known: Coverage,
) -> Result[FrozenOrderedSet[str], ValueError]:
    match failure := collected(
        case_of(known, case_id=case) for case in known.supported
    ):
        case Ok(cases):
            return Ok(
                FrozenOrderedSet.of(
                    owner for case in cases for owner in case.responsibilities
                )
                | FrozenOrderedSet("played")
            )
        case _:
            return Err(failure.error)


def validate_window(
    known: Coverage,
    *,
    entry: Fault,
) -> Result[PurePosixPath, ValueError]:
    match entry.responsibility:
        case "played" if entry.case in known.cases:
            return Err(ValueError(f"ambiguous replay ID: {entry.case}"))
        case "played":
            return source_path(entry.file)
        case _:
            return Err(
                ValueError(
                    "a played fault must belong to the played responsibility"
                )
            )


def validate_witness(
    known: Coverage,
    *,
    entry: Fault,
) -> Result[PurePosixPath, ValueError]:
    if played_window(entry.case):
        return validate_window(known, entry=entry)
    if entry.case not in known.supported:
        return Err(ValueError(UNWITNESSED))
    match failure := case_of(known, case_id=entry.case):
        case Ok(case) if entry.responsibility in case.responsibilities:
            return source_path(entry.file)
        case Ok():
            return Err(ValueError(UNWITNESSED))
        case _:
            return Err(failure.error)


def validate_rule(
    known: Coverage,
    *,
    entry: Fault,
) -> Result[Fault, ValueError]:
    if entry.rule is None:
        return Ok(entry)
    if entry.rule not in known.rules:
        return Err(
            ValueError(
                f"fault {entry.name} names unknown catalogue rule {entry.rule}"
            )
        )
    match known.cases.get(entry.case):
        case ReplayCase(rules=rules) if entry.rule not in rules:
            return Err(
                ValueError(
                    f"case {entry.case} does not witness {entry.rule} for fault {entry.name}"
                )
            )
        case _:
            return Ok(entry)


def owners_covered(
    known: Coverage,
    *,
    faults: OrderedSequence[Fault],
) -> Result[Coverage, ValueError]:
    match failure := required_owners(known):
        case Ok(owners) if (
            FrozenOrderedSet.of(entry.responsibility for entry in faults)
            != owners
        ):
            return Err(
                ValueError(
                    "every supported replay responsibility needs a production fault"
                )
            )
        case Ok():
            return Ok(known)
        case _:
            return Err(failure.error)


def case_rules_known(known: Coverage) -> Result[Coverage, ValueError]:
    match next(
        (
            (case_id, rule)
            for case_id, case in known.cases.items()
            for rule in case.rules
            if rule not in known.rules
        ),
        None,
    ):
        case (case_id, unknown):
            return Err(
                ValueError(
                    f"case {case_id} names unknown catalogue rule {unknown}"
                )
            )
        case _:
            return Ok(known)


def validate_coverage(
    known: Coverage,
    *,
    faults: OrderedSequence[Fault],
) -> Result[None, ValueError]:
    match (
        failure := collected(
            validate_witness(known, entry=entry) for entry in faults
        )
        & owners_covered(known, faults=faults)
        & case_rules_known(known)
        & collected(validate_rule(known, entry=entry) for entry in faults)
    ):
        case Ok():
            return Ok(None)
        case _:
            return Err(failure.error)


def require_unique_anchor(
    entry: Fault,
    *,
    source: bytes,
) -> Result[int, ValueError]:
    before = entry.before.encode()
    start = source.find(before)
    if (
        not before
        or before == entry.after.encode()
        or start < 0
        or source.find(before, start + 1) >= 0
    ):
        return Err(
            ValueError(
                f"fault {entry.name} must replace one unique changed fragment of {entry.file}"
            )
        )
    return Ok(start)


def validate_anchors(
    faults: OrderedSequence[Fault],
    *,
    sources: OrderedMapping[SourceKey, bytes],
) -> Result[FrozenList[int], ValueError]:
    return collected(
        require_unique_anchor(entry, source=sources.get(entry.file, b""))
        for entry in faults
    )


def check_inputs[P](
    frozen: OrderedMapping[P, bytes | None],
    *,
    listed: OrderedSet[P],
    current: OrderedMapping[P, bytes | None],
) -> Result[None, ValueError]:
    if listed != frozen.keys() or any(
        current.get(path) != original for path, original in frozen.items()
    ):
        return Err(ValueError(CHANGED_INPUTS))
    return Ok(None)


def replay_command(
    case: str,
    *,
    executable: str,
    environment: OrderedMapping[str, str],
    injected: bool,
) -> FrozenList[str]:
    if window := played_window(case):
        return FrozenList(
            executable,
            *window.arguments(environment, lock=LOCK),
        )
    return compare(
        environment,
        binary=executable,
        selection=FrozenList("--case", case),
        extra=sources(environment) if injected else FrozenList(),
        raw=injected,
    )


def replay_timing(case: str, *, replay: Replay) -> str:
    return timing(f"replay case={case}", seconds=replay.seconds)


def crash_receipt(case: str, *, status: int) -> Receipt:
    canonical = dumps(
        FrozenOrderedDict.of({
            "id": case,
            "outcome": FrozenOrderedDict.of({
                "status": "crash",
                "exit": status,
            }),
        }),
        sort_keys=True,
        separators=(",", ":"),
        default=dict,
    )
    return Receipt(canonical=canonical, status="crash", passed=False)


def detected(
    entry: Fault,
    *,
    replay: Replay,
    crashes: OrderedSequence[int],
) -> Logged[Receipt | None]:
    observed = replay.receipt
    status = observed.status if observed is not None else None
    code = replay.status
    if code in crashes:
        return Logged(
            value=crash_receipt(entry.case, status=code),
            lines=FrozenList(
                f"KILLED {entry.name}: {entry.case} crash exit={code}"
            ),
        )
    if code in REPORTED_EXITS and observed is not None and status in DETECTIONS:
        return Logged(
            value=observed,
            lines=FrozenList(
                f"KILLED {entry.name}: {entry.case} {status}{observed.location}"
            ),
        )
    verdict = "SURVIVED" if status == "pass" else "INVALID"
    return Logged(
        value=None,
        lines=FrozenList(
            f"{verdict} {entry.name}: {entry.case} status={status} exit={code}"
        ),
    )


def restored_pass(
    entry: Fault,
    *,
    replay: Replay,
    baseline: Receipt,
    faulty: Receipt | None,
) -> Logged[bool]:
    restored = replay.receipt
    if (
        replay.status
        or restored is None
        or restored != baseline
        or not restored.passed
    ):
        return Logged(
            value=False,
            lines=FrozenList(
                f"RESTORED BASELINE FAILED {entry.case}",
                *replay.diagnostics,
            ),
        )
    passed = f"RESTORED PASS {entry.case}"
    if faulty is None:
        return Logged(
            value=False,
            lines=FrozenList(passed),
        )
    digests = f"{baseline.digest} {faulty.digest} {restored.digest}"
    return Logged(
        value=True,
        lines=FrozenList(passed, f"RECEIPTS {entry.name} {digests}"),
    )


def baseline_verdict(case: str, *, replay: Replay) -> Logged[Receipt | None]:
    baseline = replay.receipt
    started = replay_timing(case, replay=replay)
    if replay.status or baseline is None or not baseline.passed:
        return Logged(
            value=None,
            lines=FrozenList(
                started,
                f"BASELINE FAILED {case}",
                *replay.diagnostics,
            ),
        )
    return Logged(
        value=baseline, lines=FrozenList(started, f"BASELINE PASS {case}")
    )


def fault_failure(
    entry: Fault,
    *,
    detection: Logged[Receipt | None],
    restored: bool,
) -> str | None:
    if restored:
        return None
    if detection.value is not None:
        return f"NOT RESTORED {entry.name}: {entry.case}"
    undetected, *_ = detection.lines
    return undetected


def fault_verdict(
    entry: Fault,
    *,
    faulty: Replay,
    restored: Replay,
    baseline: Receipt,
    crashes: OrderedSequence[int],
) -> Logged[str | None]:
    detection = detected(entry, replay=faulty, crashes=crashes)
    restoration = restored_pass(
        entry, replay=restored, baseline=baseline, faulty=detection.value
    )
    return Logged(
        value=fault_failure(
            entry, detection=detection, restored=restoration.value
        ),
        lines=FrozenList(
            replay_timing(entry.case, replay=faulty),
            *detection.lines,
            f"SELECTOR OFF fault={entry.name}",
            replay_timing(entry.case, replay=restored),
            *restoration.lines,
        ),
    )


def kill_and_restoration(entry: Fault) -> Pattern[str]:
    name, case = escape(entry.name), escape(entry.case)
    replay = rf"TIMING replay case={case}{SECONDS}"
    kill = rf"^{replay}KILLED {name}: {case} [^\n]+\n"
    rebuilt = (
        rf"TIMING restoration fault={name}{SECONDS}{INPUT_CHECK}{COMPILATION}"
    )
    selector_off = rf"SELECTOR OFF fault={name}\n{INPUT_CHECK}"
    resumed = rf"{replay}{INPUT_CHECK}RESTORED PASS {case}$(?!\nRESTORED PASS )"
    return re.compile(f"{kill}(?:{rebuilt}|{selector_off}){resumed}", MULTILINE)


def rule_coverage(
    rules: OrderedSequence[str],
    *,
    faults: OrderedSequence[Fault],
    logs: OrderedSequence[str],
) -> FrozenList[str]:
    def status(rule: str) -> str:
        if confirmed := FrozenList.of(
            entry.name
            for entry in faults
            if entry.rule == rule
            and any(kill_and_restoration(entry).search(log) for log in logs)
        ):
            return f"killed through {', '.join(confirmed)}"
        return "unknown"

    unassigned = sum(entry.rule is None for entry in faults)
    return FrozenList(
        *(f"{rule}: {status(rule)}" for rule in rules),
        f"Unassigned faults: {unassigned}",
    )
