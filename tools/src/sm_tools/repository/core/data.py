from typing import Literal, NewType, final

from std.collections import FrozenList
from std.record import record
lazy from std.collections import FrozenOrderedDict

type Status = Literal[
    "pass", "difference", "unsupported", "data-failure", "checkpoint-failure"
]
ReplayCaseId = NewType("ReplayCaseId", str)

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
    id: ReplayCaseId
    claim: Claim
    status: Status


@final
@record
class IndexCase:
    id: ReplayCaseId
    inputs: str
    responsibilities: FrozenList[Responsibility]
    rules: FrozenList[str]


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
    issues: FrozenList[int] = FrozenList()
    tags: FrozenList[str] = FrozenList()


@final
@record
class ReceiptResult:
    name: str
    outcome: Literal["passed", "failed", "incomplete"]
    receipts: FrozenList[str] = FrozenList()


@final
@record
class RunnerReceipt:
    revision: str
    selection: str
    passed: bool
    inputs: FrozenOrderedDict[str, str]
    build: FrozenList[ReceiptResult] = FrozenList()
    job: FrozenList[ReceiptResult] = FrozenList()
