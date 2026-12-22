from typing import TypedDict, final
lazy from pathlib import Path

from std.codec import Toml, TomlValue
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import raised


@final
@record
class SavedResult:
    name: str
    outcome: str
    receipts: FrozenList[str]


@final
@record
class SavedReceipt:
    revision: str
    selection: str
    passed: bool
    inputs: FrozenOrderedDict[str, str]
    build: FrozenList[SavedResult] = FrozenList()
    job: FrozenList[SavedResult] = FrozenList()


class WitnessRow(TypedDict, extra_items=TomlValue):
    outcome: str


class WitnessDetail(TypedDict, extra_items=TomlValue):
    witness: FrozenList[WitnessRow]


def saved_receipt(path: Path) -> SavedReceipt:
    text = path.read_text(encoding="utf-8")
    return raised(Toml(SavedReceipt).parse(text))


def witness_detail(path: Path) -> WitnessDetail:
    text = path.read_text(encoding="utf-8")
    return raised(Toml(WitnessDetail).parse(text))
