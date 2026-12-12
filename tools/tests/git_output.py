lazy from pathlib import Path

from std.result import Err, Ok

from sm_tools.lane.shell import land


def output(repo: Path, *arguments: str) -> str:
    match land.output(repo, *arguments):
        case Ok(text):
            return text
        case Err(refused):
            raise AssertionError(refused.message)
