lazy from collections.abc import Callable

from std.decode import decoded_json
from std.result import Err, Ok
from std.schema import Malformed
lazy from std.result import Result


def json_bytes[T](data: bytes, schema: type[T]) -> Result[T, Malformed]:
    try:
        text = data.decode()
    except UnicodeDecodeError as error:
        return Err(Malformed(message=f"Invalid UTF-8 at byte {error.start}"))
    return decoded_json(text, schema=schema)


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
