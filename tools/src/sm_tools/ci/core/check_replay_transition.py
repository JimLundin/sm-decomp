from itertools import chain
from pathlib import PurePosixPath
from typing import Final, NewType, final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, Result
lazy from std.collections import (
    OrderedSequence,
    ReadableMapping,
    ReadableSequence,
)

lazy from sm_tools.repository.core.data import BaselineCase, ReplayCaseId

DESCRIPTION: Final = (
    "Check the historical claim ledger, without executing any game or replay."
)
DISPOSITIONS: Final = FrozenOrderedSet((
    "preserved",
    "replaced",
    "retired",
    "unsupported",
    "internal",
))
WITNESSED: Final = FrozenOrderedSet(("preserved", "replaced"))
LOSSY: Final = FrozenOrderedSet(("retired", "unsupported"))

DevelopmentCheckId = NewType("DevelopmentCheckId", str)

type Key = tuple[PurePosixPath, str]
type Atom = tuple[str, FrozenList[int]]
type Entry = tuple[str, FrozenList[int]]
type Position = tuple[int, int]
type Check = tuple[str, bool]


@final
@record
class Outcome:
    status: int
    line: str


@final
@record
class Snapshot:
    path: PurePosixPath
    digest: str
    actual_digest: str
    noncomment_lines: int
    actual_lines: int
    entries: FrozenList[Entry]


@final
@record
class HistoricalClaim:
    key: Key
    digest: str
    counts: FrozenList[int]


@final
@record
class Requirement:
    claim: HistoricalClaim
    meaning: str


@final
@record
class PriorClaims:
    source: str
    snapshots: FrozenList[Snapshot]
    requirements: FrozenList[Requirement]


@final
@record
class Disposition:
    claim: HistoricalClaim
    kind: str
    reason: str
    witnesses: FrozenList[ReplayCaseId]
    losses: FrozenList[str]
    checks: FrozenList[DevelopmentCheckId]


@final
@record
class DevelopmentCheck:
    id: DevelopmentCheckId
    status: str


@final
@record
class Transition:
    source: str
    claims: FrozenList[Disposition]
    checks: FrozenList[DevelopmentCheck]


@final
@record
class InvalidTransition:
    reason: str


def held(identity: str, *, holds: bool) -> Check:
    return (f"transition does not hold: {identity}", holds)


def first_positions[K, P](
    positioned: OrderedSequence[tuple[K, P]],
) -> FrozenOrderedDict[K, P]:
    return FrozenOrderedDict(reversed(positioned))


def positioned_keys(prior: PriorClaims) -> Iterator[tuple[Key, Position]]:
    for number, snapshot in enumerate(prior.snapshots):
        for entry, (identity, _) in enumerate(snapshot.entries):
            yield ((snapshot.path, identity), (number, entry))
    after = len(prior.snapshots)
    for order, requirement in enumerate(prior.requirements):
        yield (requirement.claim.key, (after, order))


def snapshot_checks(
    snapshot: Snapshot, *, number: int, first: ReadableMapping[Key, Position]
) -> Iterator[Check]:
    path = snapshot.path
    yield held(
        f"snapshot pin: {path}", holds=snapshot.actual_digest == snapshot.digest
    )
    yield held(
        f"snapshot count: {path}",
        holds=snapshot.actual_lines == snapshot.noncomment_lines,
    )
    for entry, (identity, _) in enumerate(snapshot.entries):
        yield held(
            f"duplicate historical identity: {path}/{identity}",
            holds=first.get((path, identity)) == (number, entry),
        )


def prior_checks(prior: PriorClaims) -> Iterator[Check]:
    first = first_positions(FrozenList(positioned_keys(prior)))
    for number, snapshot in enumerate(prior.snapshots):
        yield from snapshot_checks(snapshot, number=number, first=first)
    after = len(prior.snapshots)
    for order, requirement in enumerate(prior.requirements):
        key = requirement.claim.key
        yield held(
            f"duplicate explicit requirement: {'/'.join(map(str, key))}",
            holds=first.get(key) == (after, order),
        )
        yield held(
            "explicit requirement meaning",
            holds=bool(requirement.meaning.strip()),
        )
    yield held("empty historical claims", holds=bool(first))


def prior_atoms(prior: PriorClaims) -> FrozenOrderedDict[Key, Atom]:
    snapshots = (
        ((snapshot.path, identity), (snapshot.actual_digest, counts))
        for snapshot in prior.snapshots
        for identity, counts in snapshot.entries
    )
    requirements = (
        (
            requirement.claim.key,
            (requirement.claim.digest, requirement.claim.counts),
        )
        for requirement in prior.requirements
    )
    return FrozenOrderedDict(chain(snapshots, requirements))


def claim_checks(
    claim: Disposition,
    *,
    label: str,
    floors: ReadableMapping[ReplayCaseId, BaselineCase],
    internal: ReadableMapping[DevelopmentCheckId, DevelopmentCheck],
) -> Iterator[Check]:
    disposition = claim.kind
    yield held(
        f"unresolved disposition: {label}", holds=disposition in DISPOSITIONS
    )
    yield held(f"missing reason: {label}", holds=bool(claim.reason.strip()))
    witnesses = claim.witnesses
    yield held(
        f"duplicate witness: {label}",
        holds=len(FrozenOrderedSet(witnesses)) == len(witnesses),
    )
    for witness in witnesses:
        yield held(
            f"missing replacement case: {label}/{witness}",
            holds=witness in floors,
        )
    lost = bool(claim.losses)
    if disposition in WITNESSED:
        yield from witnessed_checks(witnesses, label=label, floors=floors)
    if disposition in LOSSY:
        yield held(f"undisclosed loss: {label}", holds=lost)
    if disposition == "preserved":
        yield held(f"preserved claim with loss: {label}", holds=not lost)
    if disposition == "internal":
        yield from internal_checks(claim, label=label, internal=internal)


def passing_behaviour(case: BaselineCase | None) -> bool:
    return (
        case is not None and case.claim == "behaviour" and case.status == "pass"
    )


def witnessed_checks(
    witnesses: ReadableSequence[ReplayCaseId],
    *,
    label: str,
    floors: ReadableMapping[ReplayCaseId, BaselineCase],
) -> Iterator[Check]:
    yield held(f"replacement without witness: {label}", holds=bool(witnesses))
    yield held(
        f"replacement without passing behaviour: {label}",
        holds=any(
            passing_behaviour(floors.get(witness)) for witness in witnesses
        ),
    )


def internal_checks(
    claim: Disposition,
    *,
    label: str,
    internal: ReadableMapping[DevelopmentCheckId, DevelopmentCheck],
) -> Iterator[Check]:
    _, identity = claim.claim.key
    yield held(
        f"gameplay claim cannot become a content check: {label}",
        holds=identity.startswith("content/") and not claim.witnesses,
    )
    checks = claim.checks
    yield held(
        f"missing content proof: {label}",
        holds=bool(checks) and not claim.losses,
    )
    for check in checks:
        found = internal.get(check)
        yield held(
            f"unmeasured content check: {label}/{check}",
            holds=found is not None and found.status == "pass",
        )


def transition_checks(
    prior: PriorClaims,
    *,
    transition: Transition,
    baseline: ReadableSequence[BaselineCase],
) -> Iterator[Check]:
    yield held("historical source", holds=transition.source == prior.source)
    yield from prior_checks(prior)
    atoms = prior_atoms(prior)
    floors = FrozenOrderedDict((row.id, row) for row in baseline)
    yield held("duplicate replacement case", holds=len(floors) == len(baseline))
    internal = FrozenOrderedDict((row.id, row) for row in transition.checks)
    yield held(
        "duplicate content check", holds=len(internal) == len(transition.checks)
    )
    first = first_positions(
        FrozenList(
            (claim.claim.key, number)
            for number, claim in enumerate(transition.claims)
        )
    )
    for number, claim in enumerate(transition.claims):
        key = claim.claim.key
        label = "/".join(map(str, key))
        yield held(
            f"unknown or duplicate claim: {label}",
            holds=key in atoms and first.get(key) == number,
        )
        yield held(
            f"changed historical claim: {label}",
            holds=(claim.claim.digest, claim.claim.counts) == atoms.get(key),
        )
        yield from claim_checks(
            claim, label=label, floors=floors, internal=internal
        )
    yield held("unclassified historical claims", holds=len(first) == len(atoms))


def validate(
    prior: PriorClaims,
    transition: Transition,
    *,
    baseline: ReadableSequence[BaselineCase],
) -> Result[int, InvalidTransition]:
    failure = next(
        (
            reason
            for reason, holds in transition_checks(
                prior, transition=transition, baseline=baseline
            )
            if not holds
        ),
        None,
    )
    if failure is not None:
        return Err(InvalidTransition(reason=failure))
    return Ok(len(transition.claims))
