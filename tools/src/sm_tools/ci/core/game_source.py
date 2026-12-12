lazy from collections.abc import Sequence

GAME = "crates/game/src/"

type Place = tuple[str, int]


def holds_tests(path: str) -> bool:
    return path.endswith(("/tests.rs", "_tests.rs")) or "/tests/" in path


def quoted(text: str) -> str:
    escaped = text.replace("\\", "\\\\").replace('"', '\\"')
    return f'"{escaped}"'


def report(findings: Sequence[str]) -> tuple[str, int]:
    return "".join(f"{finding}\n" for finding in findings), int(bool(findings))
