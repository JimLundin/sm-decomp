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


BEARER_ENV: Final = "ANTHROPIC_AUTH_TOKEN"
CLAUDE_KEY: Final = "SM_CLEANROOM_ANTHROPIC_API_KEY"
CLAUDE_BEARER_ENV: Final = "SM_CLEANROOM_ANTHROPIC_AUTH_TOKEN"
CLAUDE_ROUTE: Final = "SM_CLEANROOM_ANTHROPIC_BASE_URL"


def claude_credentials(
    supplied: OrderedMapping[str, str | None],
) -> Result[FrozenOrderedDict[str, str], str]:
    token = supplied.get(CLAUDE_BEARER_ENV)
    if not token:
        return credentials(ANTHROPIC, supplied=supplied)
    if supplied.get(CLAUDE_KEY):
        return Err(f"set only one of {CLAUDE_KEY} and {CLAUDE_BEARER_ENV}")
    route = supplied.get(CLAUDE_ROUTE)
    if not route:
        return Err(
            f"set {CLAUDE_BEARER_ENV} and {CLAUDE_ROUTE} for this invocation"
        )
    if not valid_route(route):
        return Err(
            f"{CLAUDE_ROUTE} must be an HTTPS API base URL without user info, query or fragment"
        )
    return Ok(
        FrozenOrderedDict[str, str]((
            (BEARER_ENV, token),
            ("ANTHROPIC_BASE_URL", route),
        ))
    )


def valid_route(route: str) -> bool:
    return (
        fullmatch(
            r"https://[a-zA-Z0-9](?:[a-zA-Z0-9.-]*[a-zA-Z0-9])?(?:/[a-zA-Z0-9._~/-]*)?",
            route,
        )
        is not None
    )
