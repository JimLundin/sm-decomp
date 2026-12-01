import tomllib
lazy from collections.abc import Iterable, Sequence
lazy from pathlib import Path

from msgspec import ValidationError, convert
from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.repository.data import (
    Domains,
    ReplayBaseline,
    ReplayIndex,
    ReplayLock,
)
lazy from sm_tools.repository.data import BaselineCase, IndexCase

MAX_SEED_INDEX = 2**32 - 1


class RepositoryDataError(ValueError):
    pass


def read[Document](path: Path, schema: type[Document]) -> Document:
    try:
        with path.open("rb") as source:
            return convert(tomllib.load(source), schema, strict=True)
    except (UnicodeError, tomllib.TOMLDecodeError, ValidationError) as error:
        message = f"{path}: {error}"
        raise RepositoryDataError(message) from error


def unique_ids(path: Path, ids: Iterable[str]) -> None:
    seen: dict[str, None] = {}
    for identity in ids:
        if identity in seen:
            message = f"{path}: duplicate id {identity}"
            raise RepositoryDataError(message)
        seen[identity] = None


def baseline(path: Path) -> Sequence[BaselineCase]:
    return read(path, ReplayBaseline)["case"]


def index(path: Path) -> Sequence[IndexCase]:
    document = read(path, ReplayIndex)
    if (
        document["engine_api"] != "production-v1"
        or document["observation_schema"] != "semantic-v1"
    ):
        message = f"{path}: unsupported replay index schema"
        raise RepositoryDataError(message)
    cases = document["case"]
    unique_ids(path, (case["id"] for case in cases))
    for case in cases:
        owners = case["responsibilities"]
        if len(FrozenOrderedSet(owners)) != len(owners):
            message = f"{path}: duplicate responsibility for {case['id']}"
            raise RepositoryDataError(message)
        if not case["rules"] and case["inputs"] != "unavailable":
            message = f"{path}: missing rules for {case['id']}"
            raise RepositoryDataError(message)
    return cases


def domains(path: Path) -> FrozenList[str]:
    return FrozenList(
        model["name"] for model in read(path, Domains).get("model", [])
    )


def seed_starts(path: Path) -> FrozenOrderedDict[str, tuple[str, int]]:
    rows = read(path, ReplayLock).get("row", [])
    unique_ids(path, (row["id"] for row in rows))
    starts: dict[str, tuple[str, int]] = {}
    for row in rows:
        start = row["start"]
        if start != "power-on":
            capture, number = start.split(":")
            message = f"{path}: start index out of range for {row['id']}"
            try:
                index = int(number.lstrip("0") or "0")
            except ValueError as error:
                raise RepositoryDataError(message) from error
            if index > MAX_SEED_INDEX:
                raise RepositoryDataError(message)
            starts[row["id"]] = (capture, index)
    return FrozenOrderedDict(starts)
