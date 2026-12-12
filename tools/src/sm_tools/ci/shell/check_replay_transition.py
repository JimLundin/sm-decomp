import argparse
import hashlib
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Annotated, Literal
lazy from collections.abc import Mapping, Sequence

from pydantic import Field
from std.collections import FrozenList
from std.decode import decoded_toml, validated
from std.result import Err, Ok
from std.runtime import run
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


class Arguments(argparse.Namespace):
    root: Path = ROOT


@dataclass(frozen=True, slots=True)
class SnapshotRow:
    path: str
    text: str
    sha256: Sha256
    noncomment_lines: int


@dataclass(frozen=True, slots=True)
class HistoricalRow:
    source_path: str
    identity: str
    source_sha256: Sha256
    before_values: Sequence[int]


@dataclass(frozen=True, slots=True)
class RequirementRow(HistoricalRow):
    meaning: str


@dataclass(frozen=True, slots=True)
class PriorDocument:
    source: str
    snapshot: Sequence[SnapshotRow]
    requirement: Sequence[RequirementRow] = ()


@dataclass(frozen=True, slots=True)
class ClaimRow(HistoricalRow):
    disposition: str
    reason: str
    witness_case_ids: Sequence[str]
    lost_observations: Sequence[str]
    test_ids: Sequence[str] = ()


@dataclass(frozen=True, slots=True)
class CheckRow:
    id: str
    status: str
    receipt_sha256: Sha256


@dataclass(frozen=True, slots=True)
class TransitionDocument:
    format: Annotated[int, Field(ge=1, le=1)]
    source: str
    status: Literal["reviewed"]
    review_sha256: Sha256
    claim: Sequence[ClaimRow]
    development_check: Sequence[CheckRow] = ()


def document[T](path: str, source: str, schema: type[T]) -> T:
    return decoded(decoded_toml(source, schema=schema), path)


def snapshot_entries(
    fields: Mapping[str, TomlValue], prefix: str
) -> FrozenList[Entry]:
    entries: list[Entry] = []
    for name, value in fields.items():
        identity = f"{prefix}{name}"
        if isinstance(value, Mapping):
            entries.extend(snapshot_entries(value, f"{identity}."))
        else:
            count = decoded(validated(value, schema=int), identity)
            entries.append((identity, FrozenList((count,))))
    return FrozenList(entries)


def toml_entries(path: str, source: str) -> FrozenList[Entry]:
    values = document(path, source, dict[str, TomlValue])
    try:
        listed = values.get("row")
        if listed is not None:
            rows = decoded(
                validated(listed, schema=list[dict[str, TomlValue]]), "row"
            )
            return FrozenList(
                entry
                for row in rows
                for entry in snapshot_entries(
                    {key: value for key, value in row.items() if key != "row"},
                    f"{decoded(validated(row.get('row'), schema=str), 'row')}/",
                )
            )
        tables = decoded(
            validated(values, schema=dict[str, dict[str, TomlValue]]), "table"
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
            suffix = tuple(rest[:1])
        case (_, "field", *_):
            suffix = (" ".join(parts[4:]),)
        case (_, _, *_):
            suffix = ()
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


def line_entry(path: str, number: int, line: str) -> Entry:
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
            line_entry(path, number, line) for number, line in lines
        )
    )
    return Snapshot(
        path,
        row.sha256,
        hashlib.sha256(source.encode("utf-8")).hexdigest(),
        row.noncomment_lines,
        len(lines),
        entries,
    )


def historical_claim(row: HistoricalRow) -> HistoricalClaim:
    return HistoricalClaim(
        (row.source_path, row.identity),
        row.source_sha256,
        FrozenList(row.before_values),
    )


def prior_claims(path: str, source: str) -> PriorClaims:
    values = document(path, source, PriorDocument)
    return PriorClaims(
        values.source,
        FrozenList(snapshot(row) for row in values.snapshot),
        FrozenList(
            Requirement(historical_claim(row), row.meaning)
            for row in values.requirement
        ),
    )


def transition_ledger(path: str, source: str) -> Transition:
    values = document(path, source, TransitionDocument)
    return Transition(
        values.source,
        FrozenList(
            Disposition(
                historical_claim(row),
                row.disposition,
                row.reason,
                FrozenList(row.witness_case_ids),
                FrozenList(row.lost_observations),
                FrozenList(row.test_ids),
            )
            for row in values.claim
        ),
        FrozenList(
            DevelopmentCheck(row.id, row.status)
            for row in values.development_check
        ),
    )


def checked(
    prior: str,
    transition: str,
    cases: Sequence[BaselineCase],
    prior_path: str = "prior-claims.toml",
    transition_path: str = "transition.toml",
) -> Outcome:
    try:
        found = run(
            validate(
                prior_claims(prior_path, prior),
                transition_ledger(transition_path, transition),
                cases,
            )
        )
    except (ValueError, KeyError, TypeError, IndexError) as error:
        return failed(error)
    match found:
        case Ok(count):
            return Outcome(
                0,
                f"REPLAY TRANSITION OK: {count} historical claims accounted for",
            )
        case Err(invalid):
            return failed(invalid.message)


def failed(error: Exception | str) -> Outcome:
    return Outcome(1, f"REPLAY TRANSITION FAIL: {error}")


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
        prior, transition, cases, str(prior_path), str(transition_path)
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
    parser = argparse.ArgumentParser(description=DESCRIPTION)
    _ = parser.add_argument("--root", type=Path, default=ROOT)
    return check(parser.parse_args(namespace=Arguments()).root)
