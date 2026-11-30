import json
import shlex
from dataclasses import dataclass
from typing import cast

from ordered import FrozenList


class DependencyError(ValueError):
    pass


@dataclass(frozen=True, slots=True)
class IssueDependency:
    number: int
    state: str
    url: str


def dependency(row: object) -> IssueDependency:
    fields = cast("dict[str, object]", row) if isinstance(row, dict) else {}
    match fields:
        case {
            "number": int() as number,
            "state": str() as state,
            "html_url": str() as url,
        } if (
            type(number) is int
            and number > 0
            and state in {"open", "closed"}
            and url.startswith("https://")
            and not any(character.isspace() for character in url)
        ):
            return IssueDependency(number, state, url)
        case _:
            message = "GitHub returned an invalid blocked-by issue"
            raise DependencyError(message)


def open_dependencies(text: str) -> FrozenList[IssueDependency]:
    try:
        decoded = cast("object", json.loads(text))
    except json.JSONDecodeError as error:
        message = "GitHub returned invalid JSON for blocked-by issues"
        raise DependencyError(message) from error
    if not isinstance(decoded, list) or not decoded:
        message = "GitHub returned no pages of blocked-by issues"
        raise DependencyError(message)
    issues: list[IssueDependency] = []
    for page in cast("list[object]", decoded):
        if not isinstance(page, list):
            message = "GitHub returned an invalid page of blocked-by issues"
            raise DependencyError(message)
        issues.extend(dependency(row) for row in cast("list[object]", page))
    return FrozenList(issue for issue in issues if issue.state == "open")


def blocked(number: int, issue: IssueDependency) -> str:
    return (
        f"#{number} is blocked by #{issue.number}."
        f" See it with `gh issue view {shlex.quote(issue.url)}`."
    )
