from typing import assert_never
lazy from collections.abc import Callable
lazy from pathlib import Path
lazy from subprocess import CompletedProcess

from std.decode import decoded_json, decoded_toml
from std.result import Err, Ok, catching
from std.schema import Malformed
lazy from std.result import Result


def json_bytes[T](data: bytes, schema: type[T]) -> Result[T, Malformed]:
    match utf8 := catching(UnicodeDecodeError)(data.decode)():
        case Ok(text):
            return decoded_json(text, schema)
        case Err(error):
            return Err(
                Malformed(message=f"Invalid UTF-8 at byte {error.start}")
            )
        case _:
            assert_never(utf8)


def toml_bytes[T](
    data: str | bytes, *, schema: type[T]
) -> Result[T, Malformed]:
    return decoded_toml(data, schema)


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
