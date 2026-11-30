import hashlib
from dataclasses import dataclass
from string import hexdigits
lazy from collections.abc import Iterator, Mapping

from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.core.decoded import (
    array,
    is_table,
    optional_tables,
    optional_texts,
    table,
    tables,
    text,
    texts,
    toml,
)
from sm_tools.core.manifests import BaselineCase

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
LOWER_HEX = FrozenOrderedSet(hexdigits.lower())
SHA256_DIGITS = 64

type Key = tuple[str, str]
type Atom = tuple[str, FrozenList[int]]
type Entry = tuple[str, FrozenList[int]]


class InvalidTransitionError(ValueError):
    pass


@dataclass(frozen=True, slots=True)
class Outcome:
    status: int
    line: str


@dataclass(frozen=True, slots=True)
class Snapshot:
    path: str
    source: str
    digest: str
    noncomment_lines: int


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
    receipt_sha256: str


@dataclass(frozen=True, slots=True)
class Transition:
    format: int
    source: str
    status: str
    review_sha256: str
    claims: FrozenList[Disposition]
    checks: FrozenList[DevelopmentCheck]


def integer(value: object, label: str = "expected an integer") -> int:
    if not isinstance(value, int) or isinstance(value, bool):
        raise InvalidTransitionError(label)
    return value


def historical_claim(row: Mapping[str, object]) -> HistoricalClaim:
    return HistoricalClaim(
        (text(row["source_path"]), text(row["identity"])),
        text(row["source_sha256"]),
        FrozenList(integer(value) for value in array(row["before_values"])),
    )


def decode_prior(values: Mapping[str, object]) -> PriorClaims:
    return PriorClaims(
        text(values["source"]),
        FrozenList(
            Snapshot(
                text(row["path"]),
                text(row["text"]),
                text(row["sha256"]),
                integer(row["noncomment_lines"]),
            )
            for row in tables(values, "snapshot")
        ),
        FrozenList(
            Requirement(historical_claim(row), text(row["meaning"]))
            for row in optional_tables(values, "requirement")
        ),
    )


def decode_transition(values: Mapping[str, object]) -> Transition:
    return Transition(
        integer(values["format"]),
        text(values["source"]),
        text(values["status"]),
        text(values["review_sha256"]),
        FrozenList(
            Disposition(
                historical_claim(row),
                text(row["disposition"]),
                text(row["reason"]),
                texts(row, "witness_case_ids"),
                texts(row, "lost_observations"),
                optional_texts(row, "test_ids"),
            )
            for row in tables(values, "claim")
        ),
        FrozenList(
            DevelopmentCheck(
                text(row["id"]),
                text(row["status"]),
                text(row["receipt_sha256"]),
            )
            for row in optional_tables(values, "development_check")
        ),
    )


def require(identity: str, *, holds: bool) -> None:
    if not holds:
        raise InvalidTransitionError(identity)


def valid_sha256(value: str) -> bool:
    return len(value) == SHA256_DIGITS and all(
        character in LOWER_HEX for character in value
    )


def snapshot_entries(
    path: str, values: Mapping[str, object], prefix: str
) -> Iterator[Entry]:
    for name, value in values.items():
        identity = f"{prefix}{name}"
        if is_table(value):
            yield from snapshot_entries(path, table(value), f"{identity}.")
        else:
            count = integer(value, f"snapshot field: {path}/{identity}")
            yield (identity, FrozenList((count,)))


def toml_entries(path: str, source: str) -> FrozenList[Entry]:
    values = toml(source)
    groups: Iterator[tuple[str, Mapping[str, object]]]
    if "row" in values:
        groups = (
            (
                text(row["row"]),
                {key: value for key, value in row.items() if key != "row"},
            )
            for row in tables(values, "row")
        )
    else:
        groups = ((key, table(value)) for key, value in values.items())
    return FrozenList(
        entry
        for group, fields in groups
        for entry in snapshot_entries(path, fields, f"{group}/")
    )


def line_identity(path: str, parts: FrozenList[str]) -> str:
    if path.endswith("coverage.txt"):
        match parts[1]:
            case "entry":
                suffix = parts[2:3]
            case "field":
                suffix = FrozenList((" ".join(parts[4:]),))
            case _:
                suffix = FrozenList[str]()
        return "/".join((*parts[:2], *suffix))
    if path.endswith("lockstep.ratchet.txt"):
        return "/".join(parts[:3] if parts[0] == "diff" else parts[:2])
    return "/".join(parts[:2])


def line_entry(path: str, parts: FrozenList[str]) -> Entry:
    counts = FrozenList(int(part) for part in parts[2:] if part.isdecimal())
    return (line_identity(path, parts), counts)


def prior_atoms(prior: PriorClaims) -> FrozenOrderedDict[Key, Atom]:
    atoms: dict[Key, Atom] = {}
    for snapshot in prior.snapshots:
        path = snapshot.path
        source = snapshot.source
        digest = hashlib.sha256(source.encode("utf-8")).hexdigest()
        require(f"snapshot pin: {path}", holds=digest == snapshot.digest)
        lines = FrozenList(
            line
            for line in source.splitlines()
            if line.strip() and not line.startswith("#")
        )
        require(
            f"snapshot count: {path}",
            holds=len(lines) == snapshot.noncomment_lines,
        )
        entries = (
            toml_entries(path, source)
            if path.endswith(".toml")
            else FrozenList(
                line_entry(path, FrozenList(line.split())) for line in lines
            )
        )
        for identity, counts in entries:
            key = (path, identity)
            require(
                f"duplicate historical identity: {path}/{identity}",
                holds=key not in atoms,
            )
            atoms[key] = (digest, counts)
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
        atoms[key] = (claim.digest, claim.counts)
    require("empty historical claims", holds=bool(atoms))
    return FrozenOrderedDict(atoms)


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
        require(f"replacement without witness: {label}", holds=bool(witnesses))
        require(
            f"replacement without passing behaviour: {label}",
            holds=any(
                floors[witness].claim == "behaviour" and floors[witness].passing
                for witness in witnesses
            ),
        )
    if disposition in LOSSY:
        require(f"undisclosed loss: {label}", holds=lost)
    if disposition == "preserved":
        require(f"preserved claim with loss: {label}", holds=not lost)
    if disposition == "internal":
        require(
            f"gameplay claim cannot become a content check: {label}",
            holds=claim.claim.key[1].startswith("content/") and not witnesses,
        )
        checks = claim.checks
        require(
            f"missing content proof: {label}", holds=bool(checks) and not lost
        )
        for check in checks:
            require(
                f"unmeasured content check: {label}/{check}",
                holds=check in internal
                and internal[check].status == "pass"
                and valid_sha256(internal[check].receipt_sha256),
            )


def by_id[Row: (BaselineCase, DevelopmentCheck)](
    rows: FrozenList[Row], identity: str
) -> FrozenOrderedDict[str, Row]:
    keyed = FrozenOrderedDict((row.id, row) for row in rows)
    require(identity, holds=len(keyed) == len(rows))
    return keyed


def validate(
    prior: PriorClaims,
    transition: Transition,
    baseline: FrozenList[BaselineCase],
) -> int:
    require("transition format", holds=transition.format == 1)
    require("historical source", holds=transition.source == prior.source)
    require(
        "transition independent review pending",
        holds=transition.status == "reviewed",
    )
    require("review receipt pin", holds=valid_sha256(transition.review_sha256))
    atoms = prior_atoms(prior)
    floors = by_id(baseline, "duplicate replacement case")
    internal = by_id(transition.checks, "duplicate content check")
    seen: dict[Key, None] = {}
    for claim in transition.claims:
        key = claim.claim.key
        label = "/".join(key)
        require(
            f"unknown or duplicate claim: {label}",
            holds=key in atoms and key not in seen,
        )
        seen[key] = None
        require(
            f"changed historical claim: {label}",
            holds=(claim.claim.digest, claim.claim.counts) == atoms[key],
        )
        check_claim(claim, label, floors, internal)
    require("unclassified historical claims", holds=seen.keys() == atoms.keys())
    return len(seen)


def checked(
    prior: str, transition: str, baseline: FrozenList[BaselineCase]
) -> Outcome:
    try:
        count = validate(
            decode_prior(toml(prior)),
            decode_transition(toml(transition)),
            baseline,
        )
    except (ValueError, KeyError, TypeError, IndexError) as error:
        return failed(error)
    return Outcome(
        0, f"REPLAY TRANSITION OK: {count} historical claims accounted for"
    )


def failed(error: Exception) -> Outcome:
    return Outcome(1, f"REPLAY TRANSITION FAIL: {error}")
