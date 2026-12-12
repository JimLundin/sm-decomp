import argparse
import hashlib
import sys
import tomllib
from pathlib import Path
from typing import Annotated, Literal
lazy from collections.abc import Mapping, Sequence

import msgspec
from std.collections import FrozenList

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

SHA256 = r"\A[0-9a-f]{64}\Z"


class Arguments(argparse.Namespace):
    root: Path = ROOT


class SnapshotRow(msgspec.Struct, frozen=True):
    path: str
    text: str
    sha256: Annotated[str, msgspec.Meta(pattern=SHA256)]
    noncomment_lines: int


class HistoricalRow(msgspec.Struct, frozen=True):
    source_path: str
    identity: str
    source_sha256: Annotated[str, msgspec.Meta(pattern=SHA256)]
    before_values: Sequence[int]


class RequirementRow(HistoricalRow, frozen=True):
    meaning: str


class PriorDocument(msgspec.Struct, frozen=True):
    source: str
    snapshot: Sequence[SnapshotRow]
    requirement: Sequence[RequirementRow] = ()


class ClaimRow(HistoricalRow, frozen=True):
    disposition: str
    reason: str
    witness_case_ids: Sequence[str]
    lost_observations: Sequence[str]
    test_ids: Sequence[str] = ()


class CheckRow(msgspec.Struct, frozen=True):
    id: str
    status: str
    receipt_sha256: Annotated[str, msgspec.Meta(pattern=SHA256)]


class TransitionDocument(msgspec.Struct, frozen=True):
    format: Literal[1]
    source: str
    status: Literal["reviewed"]
    review_sha256: Annotated[str, msgspec.Meta(pattern=SHA256)]
    claim: Sequence[ClaimRow]
    development_check: Sequence[CheckRow] = ()


def decoded[T](path: str, source: str, schema: type[T]) -> T:
    try:
        return msgspec.convert(tomllib.loads(source), type=schema, strict=True)
    except (ValueError, TypeError) as error:
        message = f"{path}: {error}"
        raise ValueError(message) from error


def table_of(value: object, *, identity: str) -> dict[str, object]:
    try:
        return msgspec.convert(value, type=dict[str, object], strict=True)
    except msgspec.ValidationError as error:
        message = f"{identity}: {error}"
        raise ValueError(message) from error


def count_of(value: object, *, identity: str) -> int:
    try:
        return msgspec.convert(value, type=int, strict=True)
    except msgspec.ValidationError as error:
        message = f"{identity}: {error}"
        raise ValueError(message) from error


def snapshot_entries(
    fields: Mapping[str, object], prefix: str
) -> FrozenList[Entry]:
    entries: list[Entry] = []
    for name, value in fields.items():
        identity = f"{prefix}{name}"
        if isinstance(value, dict):
            table = table_of(value, identity=identity)
            entries.extend(snapshot_entries(table, f"{identity}."))
        else:
            count = count_of(value, identity=identity)
            entries.append((identity, FrozenList((count,))))
    return FrozenList(entries)


def toml_entries(path: str, source: str) -> FrozenList[Entry]:
    values = decoded(path, source, dict[str, object])
    try:
        listed = values.get("row")
        if listed is not None:
            rows = msgspec.convert(
                listed, type=list[dict[str, object]], strict=True
            )
            return FrozenList(
                entry
                for row in rows
                for entry in snapshot_entries(
                    {key: value for key, value in row.items() if key != "row"},
                    f"{msgspec.convert(row.get('row'), type=str, strict=True)}/",
                )
            )
        tables = msgspec.convert(
            values, type=dict[str, dict[str, object]], strict=True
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
    values = decoded(path, source, PriorDocument)
    return PriorClaims(
        values.source,
        FrozenList(snapshot(row) for row in values.snapshot),
        FrozenList(
            Requirement(historical_claim(row), row.meaning)
            for row in values.requirement
        ),
    )


def transition_ledger(path: str, source: str) -> Transition:
    values = decoded(path, source, TransitionDocument)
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
        count = validate(
            prior_claims(prior_path, prior),
            transition_ledger(transition_path, transition),
            cases,
        )
    except (ValueError, KeyError, TypeError, IndexError) as error:
        return failed(error)
    return Outcome(
        0, f"REPLAY TRANSITION OK: {count} historical claims accounted for"
    )


def failed(error: Exception) -> Outcome:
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
    stream = sys.stderr if result.status else sys.stdout
    _ = stream.write(f"{result.line}\n")
    _ = stream.flush()
    return result.status


def main() -> int:
    parser = argparse.ArgumentParser(description=DESCRIPTION)
    _ = parser.add_argument("--root", type=Path, default=ROOT)
    return check(parser.parse_args(namespace=Arguments()).root)
