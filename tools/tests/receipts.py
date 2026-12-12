from dataclasses import dataclass
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

from std.decode import closed_record, decoded_toml

from sm_tools.shell.decoding import decoded


@closed_record
@dataclass(frozen=True, slots=True)
class SavedResult:
    name: str
    outcome: str
    receipts: Sequence[str]


@closed_record
@dataclass(frozen=True, slots=True)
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
    return decoded(decoded_toml(text, schema=SavedReceipt), str(path))


def witness_detail(path: Path) -> WitnessDetail:
    text = path.read_text(encoding="utf-8")
    return decoded(decoded_toml(text, schema=WitnessDetail), str(path))
