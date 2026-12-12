import sys
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
from tomllib import loads
from typing import Annotated, Final, Literal, final
lazy from collections.abc import Iterator, Mapping, Sequence

from msgspec import Meta, ValidationError, convert
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Err

from sm_tools.ci.core.check_replay_transition import (
    DESCRIPTION,
    DevelopmentCheck,
    Disposition,
    Entry,
    HistoricalClaim,
    Outcome,
    PriorClaims,
    Requirement,
    Snapshot,
    Transition,
    validate,
)
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.repository_data import baseline
lazy from sm_tools.repository.core.data import BaselineCase

SHA256: Final = r"\A[0-9a-f]{64}\Z"


@final
class Arguments:
    root: Path = ROOT


@final
@record
class SnapshotRow:
    path: str
    text: str
    sha256: Annotated[str, Meta(pattern=SHA256)]
    noncomment_lines: int


@final
@record
class RequirementRow:
    source_path: str
    identity: str
    source_sha256: Annotated[str, Meta(pattern=SHA256)]
    before_values: Sequence[int]
    meaning: str


@final
@record
class PriorDocument:
    source: str
    snapshot: Sequence[SnapshotRow]
    requirement: Sequence[RequirementRow] = ()


@final
@record
class ClaimRow:
    source_path: str
    identity: str
    source_sha256: Annotated[str, Meta(pattern=SHA256)]
    before_values: Sequence[int]
    disposition: str
    reason: str
    witness_case_ids: Sequence[str]
    lost_observations: Sequence[str]
    test_ids: Sequence[str] = ()


@final
@record
class CheckRow:
    id: str
    status: str
    receipt_sha256: Annotated[str, Meta(pattern=SHA256)]


@final
@record
class TransitionDocument:
    format: Literal[1]
    source: str
    status: Literal["reviewed"]
    review_sha256: Annotated[str, Meta(pattern=SHA256)]
    claim: Sequence[ClaimRow]
    development_check: Sequence[CheckRow] = ()


def decoded[T](path: str, *, source: str, schema: type[T]) -> T:
    try:
        return convert(loads(source), type=schema, strict=True)
    except (ValueError, TypeError) as error:
        message = f"{path}: {error}"
        raise ValueError(message) from error


def snapshot_entries(
    fields: Mapping[str, object], *, prefix: str
) -> Iterator[Entry]:
    for name, value in fields.items():
        identity = f"{prefix}{name}"
        if isinstance(value, dict):
            table = convert(value, type=dict[str, object], strict=True)
            yield from snapshot_entries(table, prefix=f"{identity}.")
        else:
            yield (
                identity,
                FrozenList((historical_count(identity, value=value),)),
            )


def historical_count(identity: str, *, value: object) -> int:
    try:
        return convert(value, type=int, strict=True)
    except ValidationError as error:
        message = f"{identity}: {error}"
        raise ValueError(message) from error


def toml_entries(path: str, *, source: str) -> FrozenList[Entry]:
    values = decoded(path, source=source, schema=dict[str, object])
    try:
        listed = values.get("row")
        if listed is not None:
            rows = convert(listed, type=list[dict[str, object]], strict=True)
            return FrozenList(
                entry
                for row in rows
                for entry in snapshot_entries(
                    FrozenOrderedDict(
                        (key, value)
                        for key, value in row.items()
                        if key != "row"
                    ),
                    prefix=f"{convert(row.get('row'), type=str, strict=True)}/",
                )
            )
        tables = convert(values, type=dict[str, dict[str, object]], strict=True)
        return FrozenList(
            entry
            for name, fields in tables.items()
            for entry in snapshot_entries(fields, prefix=f"{name}/")
        )
    except (ValueError, KeyError) as error:
        message = f"{path}: {error}"
        raise ValueError(message) from error


def coverage_identity(parts: Sequence[str]) -> str | None:
    match parts:
        case (_, "entry", *rest):
            suffix = FrozenList(rest[:1])
        case (_, "field", *_):
            suffix = FrozenList((" ".join(parts[4:]),))
        case (_, _, *_):
            suffix = FrozenList[str]()
        case _:
            return None
    return "/".join((*parts[:2], *suffix))


def line_identity(path: str, *, parts: Sequence[str]) -> str | None:
    if path.endswith("coverage.txt"):
        return coverage_identity(parts)
    if path.endswith("lockstep.ratchet.txt"):
        match parts:
            case ("diff", *_):
                return "/".join(parts[:3])
            case _:
                return "/".join(parts[:2])
    return "/".join(parts[:2])


def line_entry(path: str, *, number: int, line: str) -> Entry:
    parts = FrozenList(line.split())
    identity = line_identity(path, parts=parts)
    if identity is None:
        message = f"{path}:{number}: missing historical row identity"
        raise ValueError(message)
    counts = FrozenList(int(part) for part in parts[2:] if part.isdecimal())
    return (identity, counts)


def snapshot(row: SnapshotRow) -> Snapshot:
    path, source = row.path, row.text
    lines = FrozenList(
        (number, line)
        for number, line in enumerate(source.splitlines(), start=1)
        if line.strip() and not line.startswith("#")
    )
    entries = (
        toml_entries(path, source=source)
        if path.endswith(".toml")
        else FrozenList(
            line_entry(path, number=number, line=line) for number, line in lines
        )
    )
    return Snapshot(
        path=path,
        digest=row.sha256,
        actual_digest=sha256(source.encode("utf-8")).hexdigest(),
        noncomment_lines=row.noncomment_lines,
        actual_lines=len(lines),
        entries=entries,
    )


def historical_claim(row: RequirementRow | ClaimRow) -> HistoricalClaim:
    return HistoricalClaim(
        key=(row.source_path, row.identity),
        digest=row.source_sha256,
        counts=FrozenList(row.before_values),
    )


def prior_claims(path: str, *, source: str) -> PriorClaims:
    values = decoded(path, source=source, schema=PriorDocument)
    return PriorClaims(
        source=values.source,
        snapshots=FrozenList(snapshot(row) for row in values.snapshot),
        requirements=FrozenList(
            Requirement(claim=historical_claim(row), meaning=row.meaning)
            for row in values.requirement
        ),
    )


def transition_ledger(path: str, *, source: str) -> Transition:
    values = decoded(path, source=source, schema=TransitionDocument)
    return Transition(
        source=values.source,
        claims=FrozenList(
            Disposition(
                claim=historical_claim(row),
                kind=row.disposition,
                reason=row.reason,
                witnesses=FrozenList(row.witness_case_ids),
                losses=FrozenList(row.lost_observations),
                checks=FrozenList(row.test_ids),
            )
            for row in values.claim
        ),
        checks=FrozenList(
            DevelopmentCheck(id=row.id, status=row.status)
            for row in values.development_check
        ),
    )


def checked(
    prior: str,
    *,
    transition: str,
    cases: Sequence[BaselineCase],
    prior_path: str = "prior-claims.toml",
    transition_path: str = "transition.toml",
) -> Outcome:
    try:
        validated = validate(
            prior_claims(prior_path, source=prior),
            transition=transition_ledger(transition_path, source=transition),
            baseline=cases,
        )
    except (ValueError, KeyError, TypeError, IndexError) as error:
        return failed(error)
    if isinstance(validated, Err):
        return failed(validated.error.reason)
    return Outcome(
        status=0,
        line=f"REPLAY TRANSITION OK: {validated.value} historical claims accounted for",
    )


def failed(error: object) -> Outcome:
    return Outcome(status=1, line=f"REPLAY TRANSITION FAIL: {error}")


def outcome(root: Path) -> Outcome:
    directory = root / "scenarios/replay"
    prior_path = directory / "prior-claims.toml"
    transition_path = directory / "transition.toml"
    try:
        prior = prior_path.read_bytes().decode()
        transition = transition_path.read_bytes().decode()
        cases = baseline(directory / "baseline.toml")
    except (OSError, ValueError, KeyError, TypeError) as error:
        return failed(error)
    return checked(
        prior,
        transition=transition,
        cases=cases,
        prior_path=str(prior_path),
        transition_path=str(transition_path),
    )


def check(root: Path) -> int:
    result = outcome(root)
    print(
        result.line,
        file=sys.stderr if result.status else sys.stdout,
        flush=True,
    )
    return result.status


def main() -> int:
    parser = ArgumentParser(description=DESCRIPTION)
    _ = parser.add_argument("--root", type=Path, default=ROOT)
    return check(parser.parse_args(namespace=Arguments()).root)
