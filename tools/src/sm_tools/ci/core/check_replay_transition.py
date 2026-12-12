from dataclasses import dataclass
from typing import Final, final
lazy from collections.abc import Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

lazy from sm_tools.repository.core.data import BaselineCase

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

type Key = tuple[str, str]
type Atom = tuple[str, FrozenList[int]]
type Entry = tuple[str, FrozenList[int]]


class InvalidTransitionError(ValueError):
    def __init__(self, identity: str) -> None:
        super().__init__(f"transition does not hold: {identity}")


@final
@dataclass(frozen=True, slots=True)
class Outcome:
    status: int
    line: str


@final
@dataclass(frozen=True, slots=True)
class Snapshot:
    path: str
    digest: str
    actual_digest: str
    noncomment_lines: int
    actual_lines: int
    entries: FrozenList[Entry]


@final
@dataclass(frozen=True, slots=True)
class HistoricalClaim:
    key: Key
    digest: str
    counts: FrozenList[int]


@final
@dataclass(frozen=True, slots=True)
class Requirement:
    claim: HistoricalClaim
    meaning: str


@final
@dataclass(frozen=True, slots=True)
class PriorClaims:
    source: str
    snapshots: FrozenList[Snapshot]
    requirements: FrozenList[Requirement]


@final
@dataclass(frozen=True, slots=True)
class Disposition:
    claim: HistoricalClaim
    kind: str
    reason: str
    witnesses: FrozenList[str]
    losses: FrozenList[str]
    checks: FrozenList[str]


@final
@dataclass(frozen=True, slots=True)
class DevelopmentCheck:
    id: str
    status: str


@final
@dataclass(frozen=True, slots=True)
class Transition:
    source: str
    claims: FrozenList[Disposition]
    checks: FrozenList[DevelopmentCheck]


def require(identity: str, *, holds: bool) -> None:
    if not holds:
        raise InvalidTransitionError(identity)


def prior_atoms(prior: PriorClaims) -> FrozenOrderedDict[Key, Atom]:
    atoms = FrozenOrderedDict[Key, Atom]()
    for snapshot in prior.snapshots:
        path = snapshot.path
        require(
            f"snapshot pin: {path}",
            holds=snapshot.actual_digest == snapshot.digest,
        )
        require(
            f"snapshot count: {path}",
            holds=snapshot.actual_lines == snapshot.noncomment_lines,
        )
        for identity, counts in snapshot.entries:
            key = (path, identity)
            require(
                f"duplicate historical identity: {path}/{identity}",
                holds=key not in atoms,
            )
            atoms |= FrozenOrderedDict((
                (key, (snapshot.actual_digest, counts)),
            ))
    for requirement in prior.requirements:
        claim = requirement.claim
        key = claim.key
        require(
            f"duplicate explicit requirement: {'/'.join(key)}",
            holds=key not in atoms,
        )
        require(
            "explicit requirement meaning",
            holds=bool(requirement.meaning.strip()),
        )
        atoms |= FrozenOrderedDict(((key, (claim.digest, claim.counts)),))
    require("empty historical claims", holds=bool(atoms))
    return atoms


def check_claim(
    claim: Disposition,
    label: str,
    floors: Mapping[str, BaselineCase],
    internal: Mapping[str, DevelopmentCheck],
) -> None:
    disposition = claim.kind
    require(
        f"unresolved disposition: {label}", holds=disposition in DISPOSITIONS
    )
    require(f"missing reason: {label}", holds=bool(claim.reason.strip()))
    witnesses = claim.witnesses
    require(
        f"duplicate witness: {label}",
        holds=len(FrozenOrderedSet(witnesses)) == len(witnesses),
    )
    for witness in witnesses:
        require(
            f"missing replacement case: {label}/{witness}",
            holds=witness in floors,
        )
    lost = bool(claim.losses)
    if disposition in WITNESSED:
        check_witnessed(witnesses, label, floors)
    if disposition in LOSSY:
        require(f"undisclosed loss: {label}", holds=lost)
    if disposition == "preserved":
        require(f"preserved claim with loss: {label}", holds=not lost)
    if disposition == "internal":
        check_internal(claim, label, internal)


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
) -> None:
    require(f"replacement without witness: {label}", holds=bool(witnesses))
    require(
        f"replacement without passing behaviour: {label}",
        holds=any(
            passing_behaviour(floors.get(witness)) for witness in witnesses
        ),
    )


def check_internal(
    claim: Disposition, label: str, internal: Mapping[str, DevelopmentCheck]
) -> None:
    _, identity = claim.claim.key
    require(
        f"gameplay claim cannot become a content check: {label}",
        holds=identity.startswith("content/") and not claim.witnesses,
    )
    checks = claim.checks
    require(
        f"missing content proof: {label}",
        holds=bool(checks) and not claim.losses,
    )
    for check in checks:
        found = internal.get(check)
        require(
            f"unmeasured content check: {label}/{check}",
            holds=found is not None and found.status == "pass",
        )


def validate(
    prior: PriorClaims, transition: Transition, baseline: Sequence[BaselineCase]
) -> int:
    require("historical source", holds=transition.source == prior.source)
    atoms = prior_atoms(prior)
    floors = FrozenOrderedDict((baseline_id(row), row) for row in baseline)
    require("duplicate replacement case", holds=len(floors) == len(baseline))
    internal = FrozenOrderedDict((row.id, row) for row in transition.checks)
    require(
        "duplicate content check", holds=len(internal) == len(transition.checks)
    )
    seen = FrozenOrderedSet[Key]()
    for claim in transition.claims:
        key = claim.claim.key
        label = "/".join(key)
        require(
            f"unknown or duplicate claim: {label}",
            holds=key in atoms and key not in seen,
        )
        seen |= FrozenOrderedSet((key,))
        require(
            f"changed historical claim: {label}",
            holds=(claim.claim.digest, claim.claim.counts) == atoms.get(key),
        )
        check_claim(claim, label, floors, internal)
    require("unclassified historical claims", holds=len(seen) == len(atoms))
    return len(seen)
