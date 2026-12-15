import hashlib
import sys
from argparse import ArgumentParser
from pathlib import Path
from typing import Annotated, Literal, NotRequired, TypedDict, final
lazy from collections.abc import Iterator, Mapping, Sequence

from pydantic import Field
from std.collections import FrozenList, FrozenOrderedDict
from std.decode import decoded_toml, validated
from std.record import record
from std.result import Err
from std.schema import TomlValue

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
from sm_tools.shell.decoding import decoded
from sm_tools.shell.repository_data import baseline
lazy from sm_tools.repository.core.data import BaselineCase

type Sha256 = Annotated[str, Field(pattern=r"\A[0-9a-f]{64}\z")]


@final
class Arguments:
    root: Path = ROOT


@final
@record
class SnapshotRow:
    path: str
    text: str
    sha256: Sha256
    noncomment_lines: int


class RequirementRow(TypedDict, closed=True):
    source_path: str
    identity: str
    source_sha256: Sha256
    before_values: Sequence[int]
    meaning: str


class PriorDocument(TypedDict, extra_items=TomlValue):
    source: str
    snapshot: Sequence[SnapshotRow]
    requirement: NotRequired[Sequence[RequirementRow]]


class ClaimRow(TypedDict, extra_items=TomlValue):
    source_path: str
    identity: str
    source_sha256: Sha256
    before_values: Sequence[int]
    disposition: str
    reason: str
    witness_case_ids: Sequence[str]
    lost_observations: Sequence[str]
    test_ids: NotRequired[Sequence[str]]


class CheckRow(TypedDict, extra_items=TomlValue):
    id: str
    status: str
    receipt_sha256: Sha256


class TransitionDocument(TypedDict, extra_items=TomlValue):
    format: Annotated[int, Field(ge=1, le=1)]
    source: str
    status: Literal["reviewed"]
    review_sha256: Sha256
    claim: Sequence[ClaimRow]
    development_check: NotRequired[Sequence[CheckRow]]


def document[T](path: str, source: str, *, schema: type[T]) -> T:
    return decoded(decoded_toml(source, schema), path)


def snapshot_entries(
    fields: Mapping[str, TomlValue], prefix: str
) -> Iterator[Entry]:
    for name, value in fields.items():
        identity = f"{prefix}{name}"
        if isinstance(value, Mapping):
            yield from snapshot_entries(value, f"{identity}.")
            continue
        count = decoded(validated(value, int), identity)
        yield identity, FrozenList((count,))


def toml_entries(path: str, source: str) -> FrozenList[Entry]:
    values = document(path, source, schema=dict[str, TomlValue])
    try:
        listed = values.get("row")
        if listed is not None:
            rows = decoded(validated(listed, list[dict[str, TomlValue]]), "row")
            return FrozenList(
                entry
                for row in rows
                for entry in snapshot_entries(
                    FrozenOrderedDict(
                        (key, value)
                        for key, value in row.items()
                        if key != "row"
                    ),
                    f"{decoded(validated(row.get('row'), str), 'row')}/",
                )
            )
        tables = decoded(
            validated(values, dict[str, dict[str, TomlValue]]), "table"
        )
        return FrozenList(
            entry
            for name, fields in tables.items()
            for entry in snapshot_entries(fields, f"{name}/")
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


def line_identity(path: str, parts: Sequence[str]) -> str | None:
    if path.endswith("coverage.txt"):
        return coverage_identity(parts)
    if path.endswith("lockstep.ratchet.txt"):
        match parts:
            case ("diff", *_):
                return "/".join(parts[:3])
            case _:
                return "/".join(parts[:2])
    return "/".join(parts[:2])


def line_entry(path: str, number: int, *, line: str) -> Entry:
    parts = FrozenList(line.split())
    identity = line_identity(path, parts)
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
        toml_entries(path, source)
        if path.endswith(".toml")
        else FrozenList(
            line_entry(path, number, line=line) for number, line in lines
        )
    )
    return Snapshot(
        path=path,
        digest=row.sha256,
        actual_digest=hashlib.sha256(source.encode("utf-8")).hexdigest(),
        noncomment_lines=row.noncomment_lines,
        actual_lines=len(lines),
        entries=entries,
    )


def historical_claim(row: RequirementRow | ClaimRow) -> HistoricalClaim:
    return HistoricalClaim(
        key=(row.get("source_path"), row.get("identity")),
        digest=row.get("source_sha256"),
        counts=FrozenList(row.get("before_values")),
    )


def prior_claims(path: str, source: str) -> PriorClaims:
    values = document(path, source, schema=PriorDocument)
    return PriorClaims(
        source=values.get("source"),
        snapshots=FrozenList(snapshot(row) for row in values.get("snapshot")),
        requirements=FrozenList(
            Requirement(claim=historical_claim(row), meaning=row.get("meaning"))
            for row in values.get("requirement", ())
        ),
    )


def transition_ledger(path: str, source: str) -> Transition:
    values = document(path, source, schema=TransitionDocument)
    return Transition(
        source=values.get("source"),
        claims=FrozenList(
            Disposition(
                claim=historical_claim(row),
                kind=row.get("disposition"),
                reason=row.get("reason"),
                witnesses=FrozenList(row.get("witness_case_ids")),
                losses=FrozenList(row.get("lost_observations")),
                checks=FrozenList(row.get("test_ids", ())),
            )
            for row in values.get("claim")
        ),
        checks=FrozenList(
            DevelopmentCheck(id=row.get("id"), status=row.get("status"))
            for row in values.get("development_check", ())
        ),
    )


def checked(
    prior: str,
    transition: str,
    *,
    cases: Sequence[BaselineCase],
    prior_path: str = "prior-claims.toml",
    transition_path: str = "transition.toml",
) -> Outcome:
    try:
        count = validate(
            prior_claims(prior_path, prior),
            transition_ledger(transition_path, transition),
            baseline=cases,
        )
    except (ValueError, KeyError, TypeError, IndexError) as error:
        return failed(error)
    if isinstance(count, Err):
        return failed(count.error.reason)
    return Outcome(
        status=0,
        line=f"REPLAY TRANSITION OK: {count.value} historical claims accounted for",
    )


def failed(error: Exception | str) -> Outcome:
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
        transition,
        cases=cases,
        prior_path=str(prior_path),
        transition_path=str(transition_path),
    )


def check(root: Path) -> int:
    result = outcome(root)
    destination = sys.stderr if result.status else sys.stdout
    _ = destination.write(f"{result.line}\n")
    _ = destination.flush()
    return result.status


def main() -> int:
    parser = ArgumentParser(description=DESCRIPTION)
    _ = parser.add_argument("--root", type=Path, default=ROOT)
    return check(parser.parse_args(namespace=Arguments()).root)
