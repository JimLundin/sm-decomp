from typing import Final

from std.collections import FrozenOrderedDict
from std.result import Err, Ok

from sm_tools.core.cleanroom.provider_route import (
    ANTHROPIC,
    OPENAI,
    claude_credentials,
    credentials,
)

FAKE_KEY: Final = "synthetic-key"
FAKE_ROUTE: Final = "https://gateway.example.invalid/v1"


def assert_isolated_pair(provider: str) -> None:
    supplied = FrozenOrderedDict[str, str | None]((
        (f"{provider}_BASE_URL", "https://ambient.example.invalid"),
        (f"{provider}_API_KEY", "ambient-key"),
        ("HTTPS_PROXY", "https://proxy.example.invalid"),
        (f"SM_CLEANROOM_{provider}_API_KEY", FAKE_KEY),
        (f"SM_CLEANROOM_{provider}_BASE_URL", FAKE_ROUTE),
    ))
    assert credentials(provider, supplied=supplied) == Ok(
        FrozenOrderedDict((
            (f"{provider}_API_KEY", FAKE_KEY),
            (f"{provider}_BASE_URL", FAKE_ROUTE),
        ))
    )


def test_openai_pair_ignores_ambient_routing() -> None:
    assert_isolated_pair(OPENAI)


def test_anthropic_pair_ignores_ambient_routing() -> None:
    assert_isolated_pair(ANTHROPIC)


def test_ambient_credentials_are_ignored_without_an_explicit_pair() -> None:
    supplied = FrozenOrderedDict[str, str | None]((
        ("OPENAI_API_KEY", FAKE_KEY),
        ("OPENAI_BASE_URL", FAKE_ROUTE),
    ))
    result = credentials(OPENAI, supplied=supplied)
    assert isinstance(result, Err)
    assert "set SM_CLEANROOM_OPENAI_API_KEY" in result.error


def assert_invalid_route(route: str) -> None:
    supplied = FrozenOrderedDict[str, str | None]((
        ("SM_CLEANROOM_OPENAI_API_KEY", FAKE_KEY),
        ("SM_CLEANROOM_OPENAI_BASE_URL", route),
    ))
    result = credentials(OPENAI, supplied=supplied)
    assert isinstance(result, Err)
    assert "must be an HTTPS API base URL" in result.error
    assert route not in result.error


def test_unsafe_routes_are_rejected_without_echoing_them() -> None:
    for route in (
        "http://gateway.example.invalid",
        "https://user@gateway.example.invalid",
        "https://gateway.example.invalid/v1?credential=synthetic-key",
        "https://gateway.example.invalid/v1#synthetic-key",
    ):
        assert_invalid_route(route)


def test_claude_token_forwards_only_bearer_and_route() -> None:
    supplied = FrozenOrderedDict[str, str | None]((
        ("SM_CLEANROOM_ANTHROPIC_AUTH_TOKEN", FAKE_KEY),
        ("SM_CLEANROOM_ANTHROPIC_BASE_URL", FAKE_ROUTE),
        ("ANTHROPIC_API_KEY", "ambient-key"),
    ))
    assert claude_credentials(supplied) == Ok(
        FrozenOrderedDict((
            ("ANTHROPIC_AUTH_TOKEN", FAKE_KEY),
            ("ANTHROPIC_BASE_URL", FAKE_ROUTE),
        ))
    )


def test_claude_token_refuses_mixed_credentials() -> None:
    supplied = FrozenOrderedDict[str, str | None]((
        ("SM_CLEANROOM_ANTHROPIC_AUTH_TOKEN", FAKE_KEY),
        ("SM_CLEANROOM_ANTHROPIC_API_KEY", "other-key"),
        ("SM_CLEANROOM_ANTHROPIC_BASE_URL", FAKE_ROUTE),
    ))
    result = claude_credentials(supplied)
    assert isinstance(result, Err)
    assert "set only one" in result.error
    assert FAKE_KEY not in result.error


def test_claude_token_requires_a_dedicated_route() -> None:
    supplied = FrozenOrderedDict[str, str | None]((
        ("SM_CLEANROOM_ANTHROPIC_AUTH_TOKEN", FAKE_KEY),
        ("ANTHROPIC_BASE_URL", FAKE_ROUTE),
    ))
    result = claude_credentials(supplied)
    assert isinstance(result, Err)
    assert "SM_CLEANROOM_ANTHROPIC_BASE_URL" in result.error
