from typing import TypedDict, final
lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
from std.decode import decoded_toml
from std.record import record
from std.schema import TomlValue

from sm_tools.shell.decoding import decoded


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
    return decoded(decoded_toml(text, SavedReceipt), str(path))


def witness_detail(path: Path) -> WitnessDetail:
    text = path.read_text(encoding="utf-8")
    return decoded(decoded_toml(text, WitnessDetail), str(path))
