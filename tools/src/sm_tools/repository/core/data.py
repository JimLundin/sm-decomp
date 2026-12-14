from typing import Literal, final
lazy from collections.abc import Mapping, Sequence

from std.record import record

type Status = Literal[
    "pass", "difference", "unsupported", "data-failure", "checkpoint-failure"
]
type Claim = Literal["behaviour", "boundary"]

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


@final
@record
class BaselineCase:
    id: str
    claim: Claim
    status: Status


@final
@record
class IndexCase:
    id: str
    inputs: str
    responsibilities: Sequence[Responsibility]
    rules: Sequence[str]


type FrameSpan = tuple[int, int]


@final
@record
class Milestone:
    name: str
    movie: str
    ends: str


@final
@record
class Stretch:
    name: str
    frames: FrameSpan
    issue: int


@final
@record
class RunDetails:
    cut: int | None = None
    field: str | None = None
    dependency: str | None = None


type RunStatus = Literal["pass", "difference", "unsupported"]


@final
@record
class RunOutcome:
    status: RunStatus
    details: RunDetails = RunDetails()


@final
@record
class PlayedRun:
    row: str
    start: int
    end: int
    held: int
    outcome: RunOutcome
    seed_frame: int
    power_on: bool


@final
@record
class Admitted:
    kind: Literal["borrowed", "seed-held", "masked"]
    item: str
    issues: Sequence[int] = ()
    tags: Sequence[str] = ()


@final
@record
class ReceiptResult:
    name: str
    outcome: Literal["passed", "failed", "incomplete"]
    receipts: Sequence[str] = ()


@final
@record
class RunnerReceipt:
    revision: str
    selection: str
    passed: bool
    inputs: Mapping[str, str]
    build: Sequence[ReceiptResult] = ()
    job: Sequence[ReceiptResult] = ()
