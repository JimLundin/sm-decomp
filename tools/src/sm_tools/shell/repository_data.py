from dataclasses import dataclass
from typing import Annotated, Literal, NotRequired, TypedDict
lazy from collections.abc import Iterable, Sequence
lazy from pathlib import Path

from pydantic import Field
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    tally,
)
from std.decode import closed_record, decoded_toml

from sm_tools.repository.core.data import (
    Admitted,
    Milestone,
    Model,
    PlayedRun,
    ReceiptResult,
    Responsibility,
    RunnerReceipt,
    RunOutcome,
    Stretch,
)
from sm_tools.shell import decoding
lazy from sm_tools.repository.core.data import BaselineCase, IndexCase

MAX_SEED_INDEX = 2**32 - 1

type Frame = Annotated[int, Field(ge=0)]
type Issue = Annotated[int, Field(ge=1)]
type DomainTag = Annotated[str, Field(pattern=r"^[A-Z][0-9]+\z")]
type Named = Annotated[str, Field(min_length=1)]


class ReplayBaseline(TypedDict):
    format: Annotated[int, Field(ge=0, le=(1 << 16) - 1)]
    case: Sequence[BaselineCase]


class IndexRow(TypedDict):
    id: Named
    inputs: str
    responsibilities: Annotated[Sequence[Responsibility], Field(min_length=1)]
    rules: Sequence[str]


class ReplayIndex(TypedDict):
    format: Annotated[int, Field(ge=2, le=2)]
    engine_api: Literal["production-v1"]
    observation_schema: Literal["semantic-v1"]
    case: Annotated[Sequence[IndexRow], Field(min_length=1)]


@dataclass(frozen=True, slots=True)
class MilestoneRow(Milestone):
    ends: Annotated[str, Field(pattern=r"^[^:]+:[0-9]+\z")]


class Domains(TypedDict):
    model: NotRequired[Sequence[Model]]
    milestone: NotRequired[MilestoneRow]


@dataclass(frozen=True, slots=True)
class StretchRow(Stretch):
    frames: tuple[Frame, Frame]


@dataclass(frozen=True, slots=True)
class OutcomeRow(RunOutcome):
    cut: Frame | None = None


@dataclass(frozen=True, slots=True)
class RunRow(PlayedRun):
    start: Frame
    end: Frame
    held: Frame
    outcome: OutcomeRow
    seed_frame: Frame


@dataclass(frozen=True, slots=True)
class AdmittedRow(Admitted):
    item: Named
    issues: Sequence[Issue] = ()
    tags: Sequence[DomainTag] = ()


@dataclass(frozen=True, slots=True)
class MovieProgress:
    run: Sequence[RunRow]
    stretch: Sequence[StretchRow]
    admitted: Sequence[AdmittedRow] = ()


@closed_record
@dataclass(frozen=True, slots=True)
class ResultRow(ReceiptResult):
    pass


@closed_record
@dataclass(frozen=True, slots=True)
class ReceiptRow(RunnerReceipt):
    revision: Annotated[str, Field(pattern=r"^[0-9a-f]{40}\z")]
    build: Sequence[ResultRow] = ()
    job: Sequence[ResultRow] = ()


class LockRow(TypedDict):
    id: str
    start: Annotated[str, Field(pattern=r"^(?:power-on|[^:]+:[0-9]+)\z")]


class ReplayLock(TypedDict):
    format: Annotated[int, Field(ge=2, le=2)]
    row: NotRequired[Sequence[LockRow]]


class RepositoryDataError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def decoded[Document](
    name: object, data: bytes, schema: type[Document]
) -> Document:
    try:
        text = data.decode()
    except UnicodeError as error:
        message = f"{name}: {error}"
        raise RepositoryDataError(message) from error
    found = decoded_toml(text, schema=schema)
    return decoding.decoded(found, str(name), RepositoryDataError)


def read[Document](path: Path, schema: type[Document]) -> Document:
    return decoded(path, path.read_bytes(), schema)


def unique_ids(path: Path, ids: Iterable[str]) -> None:
    repeated = next(
        (identity for identity, count in tally(ids).items() if count > 1), None
    )
    if repeated is not None:
        message = f"{path}: duplicate id {repeated}"
        raise RepositoryDataError(message)


def baseline(path: Path) -> Sequence[BaselineCase]:
    match read(path, ReplayBaseline):
        case {"case": cases}:
            return cases
        case document:
            raise KeyError(document)


def index(path: Path) -> Sequence[IndexCase]:
    match read(path, ReplayIndex):
        case {"case": cases}:
            pass
        case document:
            raise KeyError(document)
    unique_ids(path, (case_id(case) for case in cases))
    for case in cases:
        check_case(path, case)
    return cases


def case_id(case: IndexCase) -> str:
    match case:
        case {"id": identity}:
            return identity
        case _:
            raise KeyError(case)


def check_case(path: Path, case: IndexCase) -> None:
    match case:
        case {
            "id": identity,
            "responsibilities": owners,
            "rules": rules,
            "inputs": inputs,
        }:
            pass
        case _:
            raise KeyError(case)
    if len(FrozenOrderedSet(owners)) != len(owners):
        message = f"{path}: duplicate responsibility for {identity}"
        raise RepositoryDataError(message)
    if not rules and inputs != "unavailable":
        message = f"{path}: missing rules for {identity}"
        raise RepositoryDataError(message)


def domains(path: Path) -> FrozenList[str]:
    return FrozenList(
        model_name(model) for model in read(path, Domains).get("model", [])
    )


def model_name(model: Model) -> str:
    match model:
        case {"name": name}:
            return name
        case _:
            raise KeyError(model)


def own_crate(domain: str) -> str:
    return domain.replace("-", "_")


def model_crate(model: Model) -> str:
    match model:
        case {"crate": crate}:
            return crate
        case _:
            return own_crate(model_name(model))


def model_crates(path: Path) -> FrozenOrderedDict[str, str]:
    if not path.is_file():
        return FrozenOrderedDict()
    return plan_crates(path, path.read_bytes())


def plan_crates(name: object, data: bytes) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (model_name(model), model_crate(model))
        for model in decoded(name, data, Domains).get("model", [])
    )


def crate_domains(path: Path, crate: str) -> FrozenList[str]:
    housed = FrozenList(
        domain for domain, home in model_crates(path).items() if home == crate
    )
    return housed or FrozenList((crate.replace("_", "-"),))


def lock_start(row: LockRow) -> tuple[str, str]:
    match row:
        case {"id": identity, "start": start}:
            return identity, start
        case _:
            raise KeyError(row)


def seed_starts(path: Path) -> FrozenOrderedDict[str, tuple[str, int]]:
    rows = FrozenList(map(lock_start, read(path, ReplayLock).get("row", [])))
    unique_ids(path, (identity for identity, _ in rows))
    return FrozenOrderedDict(
        (identity, seed_start(path, identity, start))
        for identity, start in rows
        if start != "power-on"
    )


def seed_start(path: Path, identity: str, start: str) -> tuple[str, int]:
    capture, number = start.split(":")
    message = f"{path}: start index out of range for {identity}"
    try:
        index = int(number.lstrip("0") or "0")
    except ValueError as error:
        raise RepositoryDataError(message) from error
    if index > MAX_SEED_INDEX:
        raise RepositoryDataError(message)
    return (capture, index)
