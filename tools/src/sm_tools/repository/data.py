from typing import Annotated, Literal, NotRequired, TypedDict
lazy from collections.abc import Sequence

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
    case: Sequence[BaselineCase]


class IndexCase(TypedDict):
    id: str
    responsibilities: Sequence[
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
    ]
    rules: Sequence[str]


class ReplayIndex(TypedDict):
    case: Annotated[Sequence[IndexCase], Meta(min_length=1)]


class Model(TypedDict):
    name: str


class Domains(TypedDict):
    model: NotRequired[Sequence[Model]]


class LockRow(TypedDict):
    id: str
    start: Annotated[str, Meta(pattern=r"^(?:power-on|[^:]+:[0-9]+)\Z")]


class ReplayLock(TypedDict):
    row: NotRequired[Sequence[LockRow]]
