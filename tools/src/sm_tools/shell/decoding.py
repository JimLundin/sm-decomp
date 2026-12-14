lazy from collections.abc import Callable
lazy from pathlib import Path

from std.decode import decoded_json
from std.result import Err, Ok
from std.schema import Malformed
lazy from checks.runtime.process import CompletedProcess
lazy from std.result import Result


def json_bytes[T](data: bytes, schema: type[T]) -> Result[T, Malformed]:
    try:
        text = data.decode()
    except UnicodeDecodeError as error:
        return Err(Malformed(message=f"Invalid UTF-8 at byte {error.start}"))
    return decoded_json(text, schema)


def decoded[T](
    found: Result[T, Malformed],
    origin: str,
    refusal: Callable[[str], Exception | SystemExit] = ValueError,
) -> T:
    match found:
        case Ok(value):
            return value
        case Err(malformed):
            raise refusal(malformed.at(origin).message)


def command_text(
    result: CompletedProcess[bytes], program: str, root: Path
) -> str:
    if result.returncode:
        errors = result.stderr.decode("utf-8", errors="replace")
        message = f"{program} in {root}: {errors}"
        raise SystemExit(message)
    return result.stdout.decode("utf-8", errors="replace")
