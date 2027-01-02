from typing import (
    Annotated,
    Final,
    Literal,
    NewType,
    NotRequired,
    TypedDict,
    assert_never,
    final,
)
lazy from collections.abc import Iterator
lazy from pathlib import Path

from std import files
from std.codec import Toml, TomlValue, decode
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
)
from std.record import record
from std.result import Err, Ok, catching
from std.runtime import run
from std.schema import Length, Malformed, Pattern, Range

from sm_tools.core.collections import first_duplicate
from sm_tools.core.repository.data import (
    Admitted,
    BaselineCase,
    IndexCase,
    Milestone,
    PlayedRun,
    ReplayCaseId,
    RepositoryDataError,
    RunOutcome,
    Stretch,
)
from sm_tools.shell.application import decoding
from sm_tools.shell.application.io import is_file, read_bytes
lazy from sm_tools.core.repository.data import (
    Claim,
    Responsibility,
    RunOrigin,
    RunStatus,
    Status,
)

MAX_SEED_INDEX: Final = 2**32 - 1


class OutcomeRow(TypedDict, extra_items=TomlValue):
    status: Status


class BaselineRow(TypedDict, extra_items=TomlValue):
    id: ReplayCaseId
    claim: Claim
    expected: OutcomeRow


class ReplayBaseline(TypedDict, extra_items=TomlValue):
    format: Annotated[int, Range(least=0, most=(1 << 16) - 1)]
    case: FrozenList[BaselineRow]


type Frame = Annotated[int, Range(least=0)]
type Issue = Annotated[int, Range(least=1)]
type DomainTag = Annotated[str, Pattern(regex=r"^[A-Z][0-9]+\z")]
type Named = Annotated[str, Length(least=1)]


class IndexRow(TypedDict, extra_items=TomlValue):
    id: Named
    inputs: str
    responsibilities: Annotated[FrozenList[Responsibility], Length(least=1)]
    rules: FrozenList[str]


class ReplayIndex(TypedDict, extra_items=TomlValue):
    format: Annotated[int, Range(least=2, most=2)]
    engine_api: str
    observation_schema: str
    case: Annotated[FrozenList[IndexRow], Length(least=1)]


class Model(TypedDict, extra_items=TomlValue):
    name: str
    crate: NotRequired[str]


class Domains(TypedDict, extra_items=TomlValue):
    model: NotRequired[FrozenList[Model]]
    milestone: NotRequired[Milestone]


@final
@record
class StretchRow:
    name: str
    frames: tuple[Frame, Frame]
    issue: int


class RunOutcomeRow(TypedDict, closed=True):
    status: RunStatus
    cut: NotRequired[Frame]
    field: NotRequired[str]
    dependency: NotRequired[str]


class RunRow(TypedDict, closed=True):
    row: str
    start: Frame
    end: Frame
    held: Frame
    outcome: RunOutcomeRow
    seed_frame: Frame
    frames: NotRequired[tuple[Frame, Frame]]
    origin: RunOrigin


@final
@record
class AdmittedRow:
    kind: Literal["borrowed", "seed-held", "masked"]
    item: Named
    issues: FrozenList[Issue] = FrozenList()
    tags: FrozenList[DomainTag] = FrozenList()


class MovieRow(TypedDict, extra_items=TomlValue):
    id: Named
    frames: Annotated[int, Range(least=1)]


class MovieManifest(TypedDict, extra_items=TomlValue):
    movies: FrozenList[MovieRow]


class MovieProgress(TypedDict, extra_items=TomlValue):
    movie: Named
    run: FrozenList[RunRow]
    stretch: FrozenList[StretchRow]
    admitted: NotRequired[FrozenList[AdmittedRow]]


def stretch_of(row: StretchRow) -> Stretch:
    return Stretch(name=row.name, frames=row.frames, issue=row.issue)


def run_of(row: RunRow) -> PlayedRun:
    return PlayedRun(
        row=row.get("row"),
        start=row.get("start"),
        end=row.get("end"),
        held=row.get("held"),
        outcome=run_outcome_of(row.get("outcome")),
        seed_frame=row.get("seed_frame"),
        origin=row.get("origin"),
    )


def run_outcome_of(row: RunOutcomeRow) -> RunOutcome:
    return RunOutcome(
        status=row.get("status"),
        cut=row.get("cut"),
        field=row.get("field"),
        dependency=row.get("dependency"),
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
    capture: FrozenOrderedDict[str, CaptureSeedRow]


class MovieSeeds(TypedDict, extra_items=TomlValue):
    seed: FrozenList[RoomSeedRow]


LockRowId = NewType("LockRowId", str)


class LockRow(TypedDict, extra_items=TomlValue):
    id: LockRowId
    start: Annotated[str, Pattern(regex=r"^(?:power-on|[^:]+:[0-9]+)\z")]


class ReplayLock(TypedDict, extra_items=TomlValue):
    format: Annotated[int, Range(least=2, most=2)]
    row: NotRequired[FrozenList[LockRow]]


def refusal(message: str) -> RepositoryDataError:
    return RepositoryDataError(message=message)


def decoded[Document](
    name: object,
    *,
    data: bytes,
    schema: type[Document],
) -> Document:
    found = decoding.toml_bytes(data, schema=schema)
    return decoding.decoded(
        found,
        str(name),
        refusal=refusal,
    )


def read[Document](path: Path, *, schema: type[Document]) -> Document:
    match found := path >> files.read >> decode(Toml(schema)) > run(
        core_limit=1
    ):
        case Ok(value):
            return value
        case _:
            match found.error:
                case Malformed(message=message):
                    raise refusal(message)
                case _:
                    raise found.error


def unique_ids(path: Path, *, ids: OrderedSequence[str]) -> None:
    repeated = first_duplicate(ids)
    if repeated is not None:
        message = f"{path}: duplicate id {repeated}"
        raise RepositoryDataError(message=message)


def baseline(path: Path) -> Iterator[BaselineCase]:
    document = read(path, schema=ReplayBaseline)
    return (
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
    entries = document.get("case")
    cases = FrozenList.of(map(index_case, entries))
    unique_ids(path, ids=FrozenList.of(case.id for case in cases))
    for case in cases:
        check_case(path, case=case)
    return cases


def index_case(row: IndexRow) -> IndexCase:
    return IndexCase(
        id=ReplayCaseId(row.get("id")),
        inputs=row.get("inputs"),
        responsibilities=row.get("responsibilities"),
        rules=row.get("rules"),
    )


def check_case(path: Path, *, case: IndexCase) -> None:
    owners = case.responsibilities
    if len(FrozenOrderedSet.of(owners)) != len(owners):
        message = f"{path}: duplicate responsibility for {case.id}"
        raise RepositoryDataError(message=message)
    if not case.rules and case.inputs != "unavailable":
        message = f"{path}: missing rules for {case.id}"
        raise RepositoryDataError(message=message)


def domains(path: Path) -> Iterator[str]:
    return (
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


def model_crates(path: Path) -> OrderedMapping[str, str]:
    if not is_file(path):
        return FrozenOrderedDict()
    return plan_crates(path, data=read_bytes(path))


def plan_crates(name: object, *, data: bytes) -> OrderedMapping[str, str]:
    return FrozenOrderedDict.of_pairs(
        (model_name(model), model_crate(model))
        for model in decoded(name, data=data, schema=Domains).get(
            "model", FrozenList()
        )
    )


def crate_domains(path: Path, *, crate: str) -> FrozenList[str]:
    housed = FrozenList.of(
        domain for domain, home in model_crates(path).items() if home == crate
    )
    return housed or FrozenList(crate.replace("_", "-"))


def lock_start(row: LockRow) -> tuple[str, str]:
    match row:
        case {"id": identity, "start": start}:
            return identity, start
        case _:
            raise KeyError(row)


def seed_starts(path: Path) -> OrderedMapping[str, tuple[str, int]]:
    records = read(path, schema=ReplayLock).get("row", FrozenList())
    rows = FrozenList.of(map(lock_start, records))
    unique_ids(path, ids=FrozenList.of(identity for identity, _ in rows))
    return FrozenOrderedDict.of_pairs(
        (identity, seed_start(path, identity=identity, start=start))
        for identity, start in rows
        if start != "power-on"
    )


def seed_start(path: Path, *, identity: str, start: str) -> tuple[str, int]:
    capture, number = start.split(":")
    message = f"{path}: start index out of range for {identity}"
    match parsed := catching(ValueError)(int)(number.lstrip("0") or "0"):
        case Ok(index):
            pass
        case Err(error):
            raise RepositoryDataError(message=message) from error
        case _:
            assert_never(parsed)
    if index > MAX_SEED_INDEX:
        raise RepositoryDataError(message=message)
    return (capture, index)
