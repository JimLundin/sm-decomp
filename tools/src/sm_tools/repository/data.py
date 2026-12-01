from typing import Annotated, Literal, NotRequired, TypedDict
lazy from collections.abc import Mapping, Sequence

from msgspec import Meta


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


class ReplayBaseline(TypedDict):
    format: Annotated[int, Meta(ge=0, le=(1 << 16) - 1)]
    case: Sequence[BaselineCase]


class IndexCase(TypedDict):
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


class ReplayIndex(TypedDict):
    format: Literal[2]
    engine_api: Literal["production-v1"]
    observation_schema: Literal["semantic-v1"]
    case: Annotated[Sequence[IndexCase], Meta(min_length=1)]


class Model(TypedDict):
    name: str


Frame = Annotated[int, Meta(ge=0)]
FrameSpan = tuple[Frame, Frame]


class Milestone(TypedDict):
    name: str
    movie: str
    ends: Annotated[str, Meta(pattern=r"^[^:]+:[0-9]+\Z")]


class Domains(TypedDict):
    model: NotRequired[Sequence[Model]]
    milestone: NotRequired[Milestone]


class Stretch(TypedDict):
    name: str
    frames: FrameSpan
    issue: int


class Stretches(TypedDict):
    stretch: Sequence[Stretch]


class RunOutcome(TypedDict):
    status: Literal["pass", "difference", "unsupported"]
    cut: NotRequired[Frame]


class PlayedRun(TypedDict):
    row: str
    start: Frame
    end: Frame
    held: Frame
    outcome: RunOutcome
    seed_frame: Frame
    power_on: bool


class Played(TypedDict):
    run: Sequence[PlayedRun]


class LockRow(TypedDict):
    id: str
    start: Annotated[str, Meta(pattern=r"^(?:power-on|[^:]+:[0-9]+)\Z")]


class ReplayLock(TypedDict):
    format: Literal[2]
    row: NotRequired[Sequence[LockRow]]


class CaptureSeedRow(TypedDict):
    room_index: int
    nmi: NotRequired[int]


class RoomSeedRow(TypedDict):
    room: str
    movie_frame: int
    capture: Mapping[str, CaptureSeedRow]


class MovieSeeds(TypedDict):
    seed: Sequence[RoomSeedRow]
