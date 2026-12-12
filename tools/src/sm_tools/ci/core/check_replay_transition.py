from dataclasses import dataclass
lazy from collections.abc import Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.effect import do
from std.result import Err, Ok
lazy from std.effect import Steps
lazy from std.result import Result

lazy from sm_tools.repository.core.data import BaselineCase

DESCRIPTION = (
    "Check the historical claim ledger, without executing any game or replay."
)
DISPOSITIONS = FrozenOrderedSet((
    "preserved",
    "replaced",
    "retired",
    "unsupported",
    "internal",
))
WITNESSED = FrozenOrderedSet(("preserved", "replaced"))
LOSSY = FrozenOrderedSet(("retired", "unsupported"))

type Key = tuple[str, str]
type Atom = tuple[str, FrozenList[int]]
type Entry = tuple[str, FrozenList[int]]


@dataclass(frozen=True, slots=True)
class InvalidTransition:
    identity: str

    @property
    def message(self) -> str:
        return f"transition does not hold: {self.identity}"


@dataclass(frozen=True, slots=True)
class Outcome:
    status: int
    line: str


@dataclass(frozen=True, slots=True)
class Snapshot:
    path: str
    digest: str
    actual_digest: str
    noncomment_lines: int
    actual_lines: int
    entries: FrozenList[Entry]


@dataclass(frozen=True, slots=True)
class HistoricalClaim:
    key: Key
    digest: str
    counts: FrozenList[int]


@dataclass(frozen=True, slots=True)
class Requirement:
    claim: HistoricalClaim
    meaning: str


@dataclass(frozen=True, slots=True)
class PriorClaims:
    source: str
    snapshots: FrozenList[Snapshot]
    requirements: FrozenList[Requirement]


@dataclass(frozen=True, slots=True)
class Disposition:
    claim: HistoricalClaim
    kind: str
    reason: str
    witnesses: FrozenList[str]
    losses: FrozenList[str]
    checks: FrozenList[str]


@dataclass(frozen=True, slots=True)
class DevelopmentCheck:
    id: str
    status: str


@dataclass(frozen=True, slots=True)
class Transition:
    source: str
    claims: FrozenList[Disposition]
    checks: FrozenList[DevelopmentCheck]


type Checked[T = None] = Steps[T, InvalidTransition]


def require(identity: str, *, holds: bool) -> Result[None, InvalidTransition]:
    return Ok(None) if holds else Err(InvalidTransition(identity))


def prior_atoms(prior: PriorClaims) -> Checked[FrozenOrderedDict[Key, Atom]]:
    atoms = FrozenOrderedDict[Key, Atom]()
    for snapshot in prior.snapshots:
        path = snapshot.path
        yield from require(
            f"snapshot pin: {path}",
            holds=snapshot.actual_digest == snapshot.digest,
        )
        yield from require(
            f"snapshot count: {path}",
            holds=snapshot.actual_lines == snapshot.noncomment_lines,
        )
        for identity, counts in snapshot.entries:
            key = (path, identity)
            yield from require(
                f"duplicate historical identity: {path}/{identity}",
                holds=key not in atoms,
            )
            atoms |= FrozenOrderedDict((
                (key, (snapshot.actual_digest, counts)),
            ))
    for requirement in prior.requirements:
        claim = requirement.claim
        key = claim.key
        yield from require(
            f"duplicate explicit requirement: {'/'.join(key)}",
            holds=key not in atoms,
        )
        yield from require(
            "explicit requirement meaning",
            holds=bool(requirement.meaning.strip()),
        )
        atoms |= FrozenOrderedDict(((key, (claim.digest, claim.counts)),))
    yield from require("empty historical claims", holds=bool(atoms))
    return atoms


def check_claim(
    claim: Disposition,
    label: str,
    floors: Mapping[str, BaselineCase],
    internal: Mapping[str, DevelopmentCheck],
) -> Checked:
    disposition = claim.kind
    yield from require(
        f"unresolved disposition: {label}", holds=disposition in DISPOSITIONS
    )
    yield from require(
        f"missing reason: {label}", holds=bool(claim.reason.strip())
    )
    witnesses = claim.witnesses
    yield from require(
        f"duplicate witness: {label}",
        holds=len(FrozenOrderedSet(witnesses)) == len(witnesses),
    )
    for witness in witnesses:
        yield from require(
            f"missing replacement case: {label}/{witness}",
            holds=witness in floors,
        )
    lost = bool(claim.losses)
    if disposition in WITNESSED:
        yield from check_witnessed(witnesses, label, floors)
    if disposition in LOSSY:
        yield from require(f"undisclosed loss: {label}", holds=lost)
    if disposition == "preserved":
        yield from require(
            f"preserved claim with loss: {label}", holds=not lost
        )
    if disposition == "internal":
        yield from check_internal(claim, label, internal)


def passing_behaviour(case: BaselineCase | None) -> bool:
    match case:
        case None:
            return False
        case {"claim": claim, "expected": {"status": status}}:
            return claim == "behaviour" and status == "pass"
        case _:
            raise KeyError(case)


def baseline_id(case: BaselineCase) -> str:
    match case:
        case {"id": identity}:
            return identity
        case _:
            raise KeyError(case)


def check_witnessed(
    witnesses: Sequence[str], label: str, floors: Mapping[str, BaselineCase]
) -> Checked:
    yield from require(
        f"replacement without witness: {label}", holds=bool(witnesses)
    )
    yield from require(
        f"replacement without passing behaviour: {label}",
        holds=any(
            passing_behaviour(floors.get(witness)) for witness in witnesses
        ),
    )


def check_internal(
    claim: Disposition, label: str, internal: Mapping[str, DevelopmentCheck]
) -> Checked:
    _, identity = claim.claim.key
    yield from require(
        f"gameplay claim cannot become a content check: {label}",
        holds=identity.startswith("content/") and not claim.witnesses,
    )
    checks = claim.checks
    yield from require(
        f"missing content proof: {label}",
        holds=bool(checks) and not claim.losses,
    )
    for check in checks:
        found = internal.get(check)
        yield from require(
            f"unmeasured content check: {label}/{check}",
            holds=found is not None and found.status == "pass",
        )


@do
def validate(
    prior: PriorClaims, transition: Transition, baseline: Sequence[BaselineCase]
) -> Checked[int]:
    yield from require(
        "historical source", holds=transition.source == prior.source
    )
    atoms = yield from prior_atoms(prior)
    floors = FrozenOrderedDict((baseline_id(row), row) for row in baseline)
    yield from require(
        "duplicate replacement case", holds=len(floors) == len(baseline)
    )
    internal = FrozenOrderedDict((row.id, row) for row in transition.checks)
    yield from require(
        "duplicate content check", holds=len(internal) == len(transition.checks)
    )
    seen = FrozenOrderedSet[Key]()
    for claim in transition.claims:
        key = claim.claim.key
        label = "/".join(key)
        yield from require(
            f"unknown or duplicate claim: {label}",
            holds=key in atoms and key not in seen,
        )
        seen |= FrozenOrderedSet((key,))
        yield from require(
            f"changed historical claim: {label}",
            holds=(claim.claim.digest, claim.claim.counts) == atoms.get(key),
        )
        yield from check_claim(claim, label, floors, internal)
    yield from require(
        "unclassified historical claims", holds=len(seen) == len(atoms)
    )
    return len(seen)
