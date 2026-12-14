from functools import partial
from typing import assert_never
lazy from collections.abc import Callable
lazy from pathlib import Path
lazy from subprocess import CompletedProcess

from std.decode import decoded_json, decoded_toml
from std.result import Err, Ok
from std.schema import Malformed
lazy from std.result import Result


def _utf8(data: str | bytes) -> Result[str, Malformed]:
    if isinstance(data, str):
        return Ok(data)
    try:
        return Ok(data.decode())
    except UnicodeDecodeError as error:
        return Err(Malformed(message=f"Invalid UTF-8 at byte {error.start}"))


def json_bytes[T](data: bytes, schema: type[T]) -> Result[T, Malformed]:
    return _utf8(data) >> partial(decoded_json, schema=schema)


def toml_bytes[T](
    data: str | bytes, *, schema: type[T]
) -> Result[T, Malformed]:
    return _utf8(data) >> partial(decoded_toml, schema=schema)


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
    result: CompletedProcess[bytes], program: str, *, root: Path
) -> str:
    if result.returncode:
        errors = result.stderr.decode("utf-8", errors="replace")
        message = f"{program} in {root}: {errors}"
        raise SystemExit(message)
    return result.stdout.decode("utf-8", errors="replace")
