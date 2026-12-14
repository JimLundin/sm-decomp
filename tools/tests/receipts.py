from dataclasses import dataclass
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

from std.decode import decoded_toml
from std.record import record

from sm_tools.shell.decoding import decoded


@record
class SavedResult:
    name: str
    outcome: str
    receipts: Sequence[str]


@record
class SavedReceipt:
    revision: str
    selection: str
    passed: bool
    inputs: Mapping[str, str]
    build: Sequence[SavedResult] = ()
    job: Sequence[SavedResult] = ()


@dataclass(frozen=True, slots=True)
class WitnessRow:
    outcome: str


@dataclass(frozen=True, slots=True)
class WitnessDetail:
    witness: Sequence[WitnessRow]


def saved_receipt(path: Path) -> SavedReceipt:
    text = path.read_text(encoding="utf-8")
    return decoded(decoded_toml(text, SavedReceipt), str(path))


def witness_detail(path: Path) -> WitnessDetail:
    text = path.read_text(encoding="utf-8")
    return decoded(decoded_toml(text, WitnessDetail), str(path))
