from typing import Annotated, Literal, NotRequired, TypedDict, final
lazy from collections.abc import Mapping, Sequence

from msgspec import Meta, Struct
from std.record import record


class ExpectedOutcome(TypedDict, closed=True):
    status: Literal[
        "pass",
        "difference",
        "unsupported",
        "data-failure",
        "checkpoint-failure",
    ]


class BaselineCase(TypedDict, closed=True):
    id: str
    claim: Literal["behaviour", "boundary"]
    expected: ExpectedOutcome


class ReplayBaseline(TypedDict, closed=True):
    format: Annotated[int, Meta(ge=0, le=(1 << 16) - 1)]
    case: Sequence[BaselineCase]


class IndexCase(TypedDict, closed=True):
    id: Annotated[str, Meta(min_length=1)]
    inputs: str
    responsibilities: Annotated[
        Sequence[
            Literal[
                "blackout",
                "intro",
                "intro-rooms",
                "flashback",
                "playback",
                "save-files",
                "discovery",
                "landing-site",
                "movement",
                "audio",
                "camera",
                "ceres",
                "weapons",
                "contact",
                "shaft-picture",
                "hud",
                "appearance",
                "progress",
                "blocks",
                "doors",
                "audio-sender",
                "health",
                "colour-effects",
                "explosion",
                "departure",
            ]
        ],
        Meta(min_length=1),
    ]
    rules: Sequence[str]


class ReplayIndex(TypedDict, closed=True):
    format: Literal[2]
    engine_api: Literal["production-v1"]
    observation_schema: Literal["semantic-v1"]
    case: Annotated[Sequence[IndexCase], Meta(min_length=1)]


class Model(TypedDict, closed=True):
    name: str
    crate: NotRequired[str]


type Frame = Annotated[int, Meta(ge=0)]
type FrameSpan = tuple[Frame, Frame]


@final
@record
class Milestone:
    name: str
    movie: str
    ends: Annotated[str, Meta(pattern=r"^[^:]+:[0-9]+\Z")]


class Domains(TypedDict, closed=True):
    model: NotRequired[Sequence[Model]]
    milestone: NotRequired[Milestone]


@final
@record
class Stretch:
    name: str
    frames: FrameSpan
    issue: int


@final
class RunOutcome(Struct, frozen=True):
    status: Literal["pass", "difference", "unsupported"]
    cut: Frame | None = None
    field: str | None = None
    dependency: str | None = None


@final
@record
class PlayedRun:
    row: str
    start: Frame
    end: Frame
    held: Frame
    outcome: RunOutcome
    seed_frame: Frame
    power_on: bool


type Issue = Annotated[int, Meta(ge=1)]
type DomainTag = Annotated[str, Meta(pattern=r"^[A-Z][0-9]+\Z")]


@final
@record
class Admitted:
    kind: Literal["borrowed", "seed-held", "masked"]
    item: Annotated[str, Meta(min_length=1)]
    issues: Sequence[Issue] = ()
    tags: Sequence[DomainTag] = ()


@final
@record
class MovieProgress:
    run: Sequence[PlayedRun]
    stretch: Sequence[Stretch]
    admitted: Sequence[Admitted] = ()


@final
class ReceiptResult(Struct, frozen=True, forbid_unknown_fields=True):
    name: str
    outcome: Literal["passed", "failed", "incomplete"]
    receipts: Sequence[str] = ()


@final
class RunnerReceipt(Struct, frozen=True, forbid_unknown_fields=True):
    revision: Annotated[str, Meta(pattern=r"^[0-9a-f]{40}\Z")]
    selection: str
    passed: bool
    inputs: Mapping[str, str]
    build: Sequence[ReceiptResult] = ()
    job: Sequence[ReceiptResult] = ()


class LockRow(TypedDict, closed=True):
    id: str
    start: Annotated[str, Meta(pattern=r"^(?:power-on|[^:]+:[0-9]+)\Z")]


class ReplayLock(TypedDict, closed=True):
    format: Literal[2]
    row: NotRequired[Sequence[LockRow]]


class CaptureSeedRow(TypedDict, closed=True):
    room_index: int
    nmi: NotRequired[int]


class RoomSeedRow(TypedDict, closed=True):
    room: str
    movie_frame: int
    capture: Mapping[str, CaptureSeedRow]


class MovieSeeds(TypedDict, closed=True):
    seed: Sequence[RoomSeedRow]
