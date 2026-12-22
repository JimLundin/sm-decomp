from typing import Annotated, Literal, NewType, final, override

from std.collections import FrozenList
from std.record import error, record
from std.schema import Pattern


@final
@error
class RepositoryDataError(ValueError):
    message: str

    @override
    def __str__(self) -> str:
        return self.message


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
@record(unknown="ignore")
class Milestone:
    name: str
    movie: str
    ends: Annotated[str, Pattern(regex=r"^[^:]+:[0-9]+\z")]


@final
@record
class Stretch:
    name: str
    frames: FrameSpan
    issue: int


type RunStatus = Literal["pass", "difference", "unsupported"]
type RunOrigin = Literal["power-on", "seeded"]


@final
@record
class RunOutcome:
    status: RunStatus
    cut: int | None = None
    field: str | None = None
    dependency: str | None = None


@final
@record
class PlayedRun:
    row: str
    start: int
    end: int
    held: int
    outcome: RunOutcome
    seed_frame: int
    origin: RunOrigin


@final
@record
class Admitted:
    kind: Literal["borrowed", "seed-held", "masked"]
    item: str
    issues: FrozenList[int] = FrozenList()
    tags: FrozenList[str] = FrozenList()
