from typing import (
    Annotated,
    Final,
    Literal,
    NotRequired,
    TypedDict,
    final,
    override,
)
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

from pydantic import Field
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import error, record
from std.schema import TomlValue

from sm_tools.core.collections import first_duplicate
from sm_tools.repository.core.data import (
    Admitted,
    BaselineCase,
    IndexCase,
    Milestone,
    PlayedRun,
    ReceiptResult,
    RunDetails,
    RunnerReceipt,
    RunOutcome,
    Stretch,
)
from sm_tools.shell import decoding
lazy from sm_tools.repository.core.data import (
    Claim,
    Responsibility,
    RunStatus,
    Status,
)

MAX_SEED_INDEX: Final = 2**32 - 1


class OutcomeRow(TypedDict, extra_items=TomlValue):
    status: Status


class BaselineRow(TypedDict, extra_items=TomlValue):
    id: str
    claim: Claim
    expected: OutcomeRow


class ReplayBaseline(TypedDict, extra_items=TomlValue):
    format: Annotated[int, Field(ge=0, le=(1 << 16) - 1)]
    case: Sequence[BaselineRow]


type Frame = Annotated[int, Field(ge=0)]
type Issue = Annotated[int, Field(ge=1)]
type DomainTag = Annotated[str, Field(pattern=r"^[A-Z][0-9]+\z")]
type Named = Annotated[str, Field(min_length=1)]


class IndexRow(TypedDict, extra_items=TomlValue):
    id: Named
    inputs: str
    responsibilities: Annotated[Sequence[Responsibility], Field(min_length=1)]
    rules: Sequence[str]


class ReplayIndex(TypedDict, extra_items=TomlValue):
    format: Annotated[int, Field(ge=2, le=2)]
    engine_api: str
    observation_schema: str
    case: Annotated[Sequence[IndexRow], Field(min_length=1)]


class Model(TypedDict, extra_items=TomlValue):
    name: str
    crate: NotRequired[str]


class MilestoneRow(TypedDict, extra_items=TomlValue):
    name: str
    movie: str
    ends: Annotated[str, Field(pattern=r"^[^:]+:[0-9]+\z")]


class Domains(TypedDict, extra_items=TomlValue):
    model: NotRequired[Sequence[Model]]
    milestone: NotRequired[MilestoneRow]


@final
@record
class StretchRow:
    name: str
    frames: tuple[Frame, Frame]
    issue: int


class RunOutcomeRow(TypedDict, extra_items=TomlValue):
    status: RunStatus
    cut: NotRequired[Frame]
    field: NotRequired[str]
    dependency: NotRequired[str]


class RunRow(TypedDict, extra_items=TomlValue):
    row: str
    start: Frame
    end: Frame
    held: Frame
    outcome: RunOutcomeRow
    seed_frame: Frame
    power_on: bool


@final
@record
class AdmittedRow:
    kind: Literal["borrowed", "seed-held", "masked"]
    item: Named
    issues: Sequence[Issue] = ()
    tags: Sequence[DomainTag] = ()


class MovieRow(TypedDict, extra_items=TomlValue):
    id: Named
    category: Named
    frames: Annotated[int, Field(gt=0)]


class MovieManifest(TypedDict, extra_items=TomlValue):
    movies: Sequence[MovieRow]


class MovieProgress(TypedDict, extra_items=TomlValue):
    run: Sequence[RunRow]
    stretch: Sequence[StretchRow]
    admitted: NotRequired[Sequence[AdmittedRow]]


@final
@record
class ResultRow:
    name: str
    outcome: Literal["passed", "failed", "incomplete"]
    receipts: Sequence[str] = ()


@final
@record
class ReceiptRow:
    revision: Annotated[str, Field(pattern=r"^[0-9a-f]{40}\z")]
    selection: str
    passed: bool
    inputs: Mapping[str, str]
    build: Sequence[ResultRow] = ()
    job: Sequence[ResultRow] = ()


def receipt_result(row: ResultRow) -> ReceiptResult:
    return ReceiptResult(
        name=row.name, outcome=row.outcome, receipts=row.receipts
    )


def read_receipt(path: Path) -> RunnerReceipt:
    row = read(path, schema=ReceiptRow)
    return RunnerReceipt(
        revision=row.revision,
        selection=row.selection,
        passed=row.passed,
        inputs=row.inputs,
        build=FrozenList(map(receipt_result, row.build)),
        job=FrozenList(map(receipt_result, row.job)),
    )


def milestone_of(row: MilestoneRow) -> Milestone:
    return Milestone(
        name=row.get("name"), movie=row.get("movie"), ends=row.get("ends")
    )


def stretch_of(row: StretchRow) -> Stretch:
    return Stretch(name=row.name, frames=row.frames, issue=row.issue)


def run_of(row: RunRow) -> PlayedRun:
    outcome = row.get("outcome")
    return PlayedRun(
        row=row.get("row"),
        start=row.get("start"),
        end=row.get("end"),
        held=row.get("held"),
        outcome=RunOutcome(
            status=outcome.get("status"),
            details=RunDetails(
                cut=outcome.get("cut"),
                field=outcome.get("field"),
                dependency=outcome.get("dependency"),
            ),
        ),
        seed_frame=row.get("seed_frame"),
        power_on=row.get("power_on"),
    )


def admission_of(row: AdmittedRow) -> Admitted:
    return Admitted(
        kind=row.kind, item=row.item, issues=row.issues, tags=row.tags
    )


class CaptureSeedRow(TypedDict, extra_items=TomlValue):
    room_index: int
    nmi: NotRequired[int]


class RoomSeedRow(TypedDict, extra_items=TomlValue):
    room: str
    movie_frame: int
    capture: Mapping[str, CaptureSeedRow]


class MovieSeeds(TypedDict, extra_items=TomlValue):
    seed: Sequence[RoomSeedRow]


class LockRow(TypedDict, extra_items=TomlValue):
    id: str
    start: Annotated[str, Field(pattern=r"^(?:power-on|[^:]+:[0-9]+)\z")]


class ReplayLock(TypedDict, extra_items=TomlValue):
    format: Annotated[int, Field(ge=2, le=2)]
    row: NotRequired[Sequence[LockRow]]


@final
@error
class RepositoryDataError(ValueError):
    message: str

    @override
    def __str__(self) -> str:
        return self.message


def decoded[Document](
    name: object, *, data: bytes, schema: type[Document]
) -> Document:
    found = decoding.toml_bytes(data, schema=schema)
    return decoding.decoded(
        found,
        str(name),
        refusal=lambda message: RepositoryDataError(message=message),
    )


def read[Document](path: Path, *, schema: type[Document]) -> Document:
    return decoded(path, data=path.read_bytes(), schema=schema)


def unique_ids(path: Path, *, ids: Sequence[str]) -> None:
    repeated = first_duplicate(ids)
    if repeated is not None:
        message = f"{path}: duplicate id {repeated}"
        raise RepositoryDataError(message=message)


def baseline(path: Path) -> FrozenList[BaselineCase]:
    document = read(path, schema=ReplayBaseline)
    return FrozenList(
        BaselineCase(
            id=row.get("id"),
            claim=row.get("claim"),
            status=baseline_status(row),
        )
        for row in document.get("case")
    )


def baseline_status(row: BaselineRow) -> Status:
    outcome = row.get("expected")
    return outcome.get("status")


def index(path: Path) -> FrozenList[IndexCase]:
    document = read(path, schema=ReplayIndex)
    if document.get("engine_api") != "production-v1":
        message = f"{path}: engine_api: expected production-v1"
        raise RepositoryDataError(message=message)
    if document.get("observation_schema") != "semantic-v1":
        message = f"{path}: observation_schema: expected semantic-v1"
        raise RepositoryDataError(message=message)
    cases = FrozenList(map(index_case, document.get("case")))
    unique_ids(path, ids=FrozenList(case.id for case in cases))
    for case in cases:
        check_case(path, case=case)
    return cases


def index_case(row: IndexRow) -> IndexCase:
    return IndexCase(
        id=row.get("id"),
        inputs=row.get("inputs"),
        responsibilities=row.get("responsibilities"),
        rules=row.get("rules"),
    )


def check_case(path: Path, *, case: IndexCase) -> None:
    owners = case.responsibilities
    if len(FrozenOrderedSet(owners)) != len(owners):
        message = f"{path}: duplicate responsibility for {case.id}"
        raise RepositoryDataError(message=message)
    if not case.rules and case.inputs != "unavailable":
        message = f"{path}: missing rules for {case.id}"
        raise RepositoryDataError(message=message)


def domains(path: Path) -> FrozenList[str]:
    return FrozenList(
        model_name(model)
        for model in read(path, schema=Domains).get("model", FrozenList())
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
    return plan_crates(path, data=path.read_bytes())


def plan_crates(name: object, *, data: bytes) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (model_name(model), model_crate(model))
        for model in decoded(name, data=data, schema=Domains).get(
            "model", FrozenList()
        )
    )


def crate_domains(path: Path, *, crate: str) -> FrozenList[str]:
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
    rows = FrozenList(
        map(lock_start, read(path, schema=ReplayLock).get("row", FrozenList()))
    )
    unique_ids(path, ids=FrozenList(identity for identity, _ in rows))
    return FrozenOrderedDict(
        (identity, seed_start(path, identity=identity, start=start))
        for identity, start in rows
        if start != "power-on"
    )


def seed_start(path: Path, *, identity: str, start: str) -> tuple[str, int]:
    capture, number = start.split(":")
    message = f"{path}: start index out of range for {identity}"
    try:
        index = int(number.lstrip("0") or "0")
    except ValueError as error:
        raise RepositoryDataError(message=message) from error
    if index > MAX_SEED_INDEX:
        raise RepositoryDataError(message=message)
    return (capture, index)
