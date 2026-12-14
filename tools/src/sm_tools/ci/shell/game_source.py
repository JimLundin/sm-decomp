import sys
from pathlib import Path
lazy from collections.abc import Callable, Sequence

from std.collections import FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.core.game_source import GAME, Place, report
from sm_tools.shell import changes
from sm_tools.shell.process import CommandError
from sm_tools.shell.sources import rust_sources


def working_files(root: Path) -> FrozenOrderedDict[str, str]:
    return rust_sources(root, (GAME,))


def files_at(root: Path, commit: str) -> FrozenOrderedDict[str, str]:
    return changes.files_at(root, commit, (GAME,))


def added(root: Path, commit: str) -> FrozenOrderedSet[Place]:
    return FrozenOrderedSet(
        (line.path, line.number)
        for line in changes.added(root, commit, (GAME,))
    )


def printed(findings: Sequence[str]) -> int:
    text, status = report(findings)
    _ = sys.stdout.write(text)
    return status


def command(
    usage: str, check: Callable[[Path, str], int], write: Callable[[Path], int]
) -> int:
    root = Path(changes.git(Path(), "rev-parse", "--show-toplevel").strip())
    try:
        match sys.argv[1:]:
            case ["--write"]:
                return write(root)
            case [base] if not base.startswith("-"):
                return check(root, changes.merge_base(root, base))
            case _:
                _ = sys.stderr.write(usage)
                return 2
    except CommandError as error:
        _ = sys.stderr.write(f"{error}\n")
        return 2
