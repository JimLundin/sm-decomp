import json
from dataclasses import dataclass
from typing import cast

from ordered import FrozenList

from sm_tools.core.decoded import array, field, integer, text


@dataclass(frozen=True, slots=True)
class BaselineCase:
    id: str
    claim: str
    passing: bool


@dataclass(frozen=True, slots=True)
class IndexCase:
    id: str
    responsibilities: FrozenList[str]
    rules: FrozenList[str]


def baseline_case(value: object) -> BaselineCase:
    claim = text(field(value, "claim"))
    passing = field(value, "passing")
    if claim not in {"behaviour", "boundary"} or not isinstance(passing, bool):
        message = "invalid baseline case"
        raise ValueError(message)
    return BaselineCase(text(field(value, "id")), claim, passing)


def index_case(value: object) -> IndexCase:
    return IndexCase(
        text(field(value, "id")),
        FrozenList(
            text(item) for item in array(field(value, "responsibilities"))
        ),
        FrozenList(text(item) for item in array(field(value, "rules"))),
    )


def baseline(output: bytes) -> FrozenList[BaselineCase]:
    return FrozenList(
        baseline_case(row) for row in array(cast("object", json.loads(output)))
    )


def index(output: bytes) -> FrozenList[IndexCase]:
    return FrozenList(
        index_case(row) for row in array(cast("object", json.loads(output)))
    )


def domains(output: bytes) -> FrozenList[str]:
    return FrozenList(
        text(row) for row in array(cast("object", json.loads(output)))
    )


@dataclass(frozen=True, slots=True)
class LockRow:
    id: str
    seed: tuple[str, int] | None


def lock_row(value: object) -> LockRow:
    seed = field(value, "seed")
    return LockRow(
        text(field(value, "id")),
        None
        if seed is None
        else (text(field(seed, "capture")), integer(field(seed, "index"))),
    )


def lock(output: bytes) -> FrozenList[LockRow]:
    return FrozenList(
        lock_row(row) for row in array(cast("object", json.loads(output)))
    )
