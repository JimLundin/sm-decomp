lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import msgspec


class SavedResult(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    name: str
    outcome: str
    receipts: Sequence[str]


class SavedReceipt(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    revision: str
    selection: str
    passed: bool
    inputs: Mapping[str, str]
    build: Sequence[SavedResult] = ()
    job: Sequence[SavedResult] = ()


class WitnessRow(msgspec.Struct, frozen=True):
    outcome: str


class WitnessDetail(msgspec.Struct, frozen=True):
    witness: Sequence[WitnessRow]


def saved_receipt(path: Path) -> SavedReceipt:
    return msgspec.toml.decode(path.read_bytes(), type=SavedReceipt)


def witness_detail(path: Path) -> WitnessDetail:
    return msgspec.toml.decode(path.read_bytes(), type=WitnessDetail)
