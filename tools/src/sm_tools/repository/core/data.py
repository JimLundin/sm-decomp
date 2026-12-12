from dataclasses import dataclass
from typing import Literal, NotRequired, TypedDict
lazy from collections.abc import Mapping, Sequence


class ExpectedOutcome(TypedDict):
    status: Literal[
        "pass",
        "difference",
        "unsupported",
        "data-failure",
        "checkpoint-failure",
    ]


class BaselineCase(TypedDict):
    id: str
    claim: Literal["behaviour", "boundary"]
    expected: ExpectedOutcome


type Responsibility = Literal[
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


class IndexCase(TypedDict):
    id: str
    inputs: str
    responsibilities: Sequence[Responsibility]
    rules: Sequence[str]


class Model(TypedDict):
    name: str
    crate: NotRequired[str]


type FrameSpan = tuple[int, int]


@dataclass(frozen=True, slots=True)
class Milestone:
    name: str
    movie: str
    ends: str


@dataclass(frozen=True, slots=True)
class Stretch:
    name: str
    frames: FrameSpan
    issue: int


@dataclass(frozen=True, slots=True)
class RunOutcome:
    status: Literal["pass", "difference", "unsupported"]
    cut: int | None = None
    field: str | None = None
    dependency: str | None = None


@dataclass(frozen=True, slots=True)
class PlayedRun:
    row: str
    start: int
    end: int
    held: int
    outcome: RunOutcome
    seed_frame: int
    power_on: bool


@dataclass(frozen=True, slots=True)
class Admitted:
    kind: Literal["borrowed", "seed-held", "masked"]
    item: str
    issues: Sequence[int] = ()
    tags: Sequence[str] = ()


@dataclass(frozen=True, slots=True)
class ReceiptResult:
    name: str
    outcome: Literal["passed", "failed", "incomplete"]
    receipts: Sequence[str] = ()


@dataclass(frozen=True, slots=True)
class RunnerReceipt:
    revision: str
    selection: str
    passed: bool
    inputs: Mapping[str, str]
    build: Sequence[ReceiptResult] = ()
    job: Sequence[ReceiptResult] = ()


class CaptureSeedRow(TypedDict):
    room_index: int
    nmi: NotRequired[int]


class RoomSeedRow(TypedDict):
    room: str
    movie_frame: int
    capture: Mapping[str, CaptureSeedRow]


class MovieSeeds(TypedDict):
    seed: Sequence[RoomSeedRow]
