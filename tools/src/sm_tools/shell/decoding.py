lazy from collections.abc import Callable

from std.result import Err, Ok
lazy from std.result import Result
lazy from std.schema import Malformed


def decoded[T](
    found: Result[T, Malformed],
    origin: str,
    refusal: Callable[[str], Exception] = ValueError,
) -> T:
    match found:
        case Ok(value):
            return value
        case Err(malformed):
            raise refusal(malformed.at(origin).message)
