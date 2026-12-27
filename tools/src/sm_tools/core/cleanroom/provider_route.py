from re import fullmatch
from typing import Final

from std.collections import FrozenOrderedDict, OrderedMapping
from std.result import Err, Ok, Result

OPENAI: Final = "OPENAI"
ANTHROPIC: Final = "ANTHROPIC"


def credentials(
    provider: str,
    *,
    supplied: OrderedMapping[str, str | None],
) -> Result[FrozenOrderedDict[str, str], str]:
    key_name = f"{provider}_API_KEY"
    route_name = f"{provider}_BASE_URL"
    key = supplied.get(f"SM_CLEANROOM_{key_name}")
    route = supplied.get(f"SM_CLEANROOM_{route_name}")
    if not key or not route:
        message = f"set SM_CLEANROOM_{key_name} and SM_CLEANROOM_{route_name} for this invocation"
        return Err(message)
    if not valid_route(route):
        message = f"SM_CLEANROOM_{route_name} must be an HTTPS API base URL without user info, query or fragment"
        return Err(message)
    return Ok(FrozenOrderedDict(((key_name, key), (route_name, route))))


def valid_route(route: str) -> bool:
    return (
        fullmatch(
            r"https://[a-zA-Z0-9](?:[a-zA-Z0-9.-]*[a-zA-Z0-9])?(?:/[a-zA-Z0-9._~/-]*)?",
            route,
        )
        is not None
    )
