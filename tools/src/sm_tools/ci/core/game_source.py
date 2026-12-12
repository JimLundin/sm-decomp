from typing import Final
lazy from collections.abc import Sequence

GAME: Final = "crates/game/src/"

type Place = tuple[str, int]


def quoted(text: str) -> str:
    escaped = text.replace("\\", "\\\\").replace('"', '\\"')
    return f'"{escaped}"'


def report(findings: Sequence[str]) -> tuple[str, int]:
    return "".join(f"{finding}\n" for finding in findings), int(bool(findings))
