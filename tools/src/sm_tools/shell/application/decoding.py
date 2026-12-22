from typing import TypeForm, assert_never
lazy from collections.abc import Callable
lazy from pathlib import Path
lazy from subprocess import CompletedProcess

from std.codec import Json, Toml, Utf8
from std.result import Err, Ok, Steps, do
from std.schema import Malformed
lazy from std.result import Result


@do
def json_bytes[T](data: bytes, schema: TypeForm[T]) -> Steps[T, Malformed]:
    text = yield from Utf8.parse(data)
    document = yield from Json(schema).parse(text)
    return document


@do
def toml_bytes[T](
    data: str | bytes,
    *,
    schema: TypeForm[T],
) -> Steps[T, Malformed]:
    match data:
        case bytes():
            text = yield from Utf8.parse(data)
        case _:
            text = data
    document = yield from Toml(schema).parse(text)
    return document


def decoded[T](
    found: Result[T, Malformed],
    origin: str,
    *,
    refusal: Callable[[str], Exception | SystemExit] = ValueError,
) -> T:
    match found:
        case Ok(value):
            return value
        case Err(malformed):
            raise refusal(malformed.at(origin).message)
        case _:
            assert_never(found)


def command_text(
    result: CompletedProcess[bytes],
    program: str,
    *,
    root: Path,
) -> str:
    if result.returncode:
        errors = result.stderr.decode("utf-8", errors="replace")
        message = f"{program} in {root}: {errors}"
        raise SystemExit(message)
    return result.stdout.decode("utf-8", errors="replace")
