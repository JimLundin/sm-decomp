from typing import Final
lazy from collections.abc import Iterable, Sequence
lazy from pathlib import Path

import msgspec
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.repository.core.data import (
    Domains,
    ReplayBaseline,
    ReplayIndex,
    ReplayLock,
)
lazy from sm_tools.repository.core.data import (
    BaselineCase,
    IndexCase,
    LockRow,
    Model,
)

MAX_SEED_INDEX: Final = 2**32 - 1


class RepositoryDataError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def decoded[Document](
    name: object, *, data: bytes, schema: type[Document]
) -> Document:
    try:
        return msgspec.toml.decode(data, type=schema, strict=True)
    except (UnicodeError, msgspec.DecodeError) as error:
        message = f"{name}: {error}"
        raise RepositoryDataError(message) from error


def read[Document](path: Path, *, schema: type[Document]) -> Document:
    return decoded(path, data=path.read_bytes(), schema=schema)


def unique_ids(path: Path, *, ids: Iterable[str]) -> None:
    listed = FrozenList(ids)
    firsts = FrozenOrderedDict(
        (identity, index)
        for index, identity in reversed(FrozenList(enumerate(listed)))
    )
    duplicate = next(
        (
            identity
            for index, identity in enumerate(listed)
            if firsts.get(identity) != index
        ),
        None,
    )
    if duplicate is not None:
        message = f"{path}: duplicate id {duplicate}"
        raise RepositoryDataError(message)


def baseline(path: Path) -> Sequence[BaselineCase]:
    match read(path, schema=ReplayBaseline):
        case {"case": cases}:
            return cases
        case document:
            raise KeyError(document)


def index(path: Path) -> Sequence[IndexCase]:
    match read(path, schema=ReplayIndex):
        case {"case": cases}:
            pass
        case document:
            raise KeyError(document)
    unique_ids(path, ids=(case_id(case) for case in cases))
    for case in cases:
        check_case(path, case=case)
    return cases


def case_id(case: IndexCase) -> str:
    match case:
        case {"id": identity}:
            return identity
        case _:
            raise KeyError(case)


def check_case(path: Path, *, case: IndexCase) -> None:
    match case:
        case {
            "id": identity,
            "responsibilities": owners,
            "rules": rules,
            "inputs": inputs,
        }:
            pass
        case _:
            raise KeyError(case)
    if len(FrozenOrderedSet(owners)) != len(owners):
        message = f"{path}: duplicate responsibility for {identity}"
        raise RepositoryDataError(message)
    if not rules and inputs != "unavailable":
        message = f"{path}: missing rules for {identity}"
        raise RepositoryDataError(message)


def domains(path: Path) -> FrozenList[str]:
    return FrozenList(
        model_name(model)
        for model in read(path, schema=Domains).get("model", ())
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


def model_crates(path: Path) -> FrozenOrderedDict[str, str]:
    if not path.is_file():
        return FrozenOrderedDict()
    return plan_crates(path, data=path.read_bytes())


def plan_crates(name: object, *, data: bytes) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (model_name(model), model_crate(model))
        for model in decoded(name, data=data, schema=Domains).get("model", ())
    )


def crate_domains(path: Path, *, crate: str) -> FrozenList[str]:
    housed = FrozenList(
        domain for domain, home in model_crates(path).items() if home == crate
    )
    return housed or FrozenList((crate.replace("_", "-"),))


def lock_start(row: LockRow) -> tuple[str, str]:
    match row:
        case {"id": identity, "start": start}:
            return identity, start
        case _:
            raise KeyError(row)


def seed_starts(path: Path) -> FrozenOrderedDict[str, tuple[str, int]]:
    rows = FrozenList(
        map(lock_start, read(path, schema=ReplayLock).get("row", ()))
    )
    unique_ids(path, ids=(identity for identity, _ in rows))
    return FrozenOrderedDict(
        (identity, seed_start(path, identity=identity, start=start))
        for identity, start in rows
        if start != "power-on"
    )


def seed_start(path: Path, *, identity: str, start: str) -> tuple[str, int]:
    capture, number = start.split(":")
    message = f"{path}: start index out of range for {identity}"
    try:
        index = int(number.lstrip("0") or "0")
    except ValueError as error:
        raise RepositoryDataError(message) from error
    if index > MAX_SEED_INDEX:
        raise RepositoryDataError(message)
    return (capture, index)
