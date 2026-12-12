from typing import assert_never, final
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

from std.decode import closed_record, decode_toml
from std.record import record
from std.result import Err, Ok


@final
@closed_record
@record
class SavedResult:
    name: str
    outcome: str
    receipts: Sequence[str]


@final
@closed_record
@record
class SavedReceipt:
    revision: str
    selection: str
    passed: bool
    inputs: Mapping[str, str]
    build: Sequence[SavedResult] = ()
    job: Sequence[SavedResult] = ()


@final
@record
class WitnessRow:
    outcome: str


@final
@record
class WitnessDetail:
    witness: Sequence[WitnessRow]


def decoded[T](path: Path, schema: type[T]) -> T:
    match result := decode_toml(
        path.read_text(encoding="utf-8"), schema=schema
    ):
        case Ok(value=value):
            return value
        case Err(error=error):
            message = f"{path}: {error.message}"
            raise ValueError(message)
        case _:
            assert_never(result)


def saved_receipt(path: Path) -> SavedReceipt:
    return decoded(path, SavedReceipt)


def witness_detail(path: Path) -> WitnessDetail:
    return decoded(path, WitnessDetail)
