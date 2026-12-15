import sys
from pathlib import Path
from subprocess import CalledProcessError
lazy from collections.abc import Callable

from std.collections import FrozenOrderedSet
from std.result import Err, catching
lazy from std.collections import OrderedMapping, OrderedSet, ReadableSequence

from sm_tools.ci.core.game_source import GAME, Place, report
from sm_tools.shell import changes
from sm_tools.shell.changes import merge_base
from sm_tools.shell.process import output
from sm_tools.shell.sources import rust_sources


def working_files(root: Path) -> OrderedMapping[str, str]:
    return rust_sources(root, (GAME,))


def files_at(root: Path, commit: str) -> OrderedMapping[str, str]:
    return changes.files_at(root, commit=commit, folders=(GAME,))


def added(root: Path, commit: str) -> OrderedSet[Place]:
    return FrozenOrderedSet(
        (str(line.path), line.number)
        for line in changes.added(root, base=commit, folders=(GAME,))
    )


def printed(findings: ReadableSequence[str]) -> int:
    text, status = report(findings)
    _ = sys.stdout.write(text)
    return status


@catching(CalledProcessError)
def dispatch(
    root: Path,
    usage: str,
    *,
    check: Callable[[Path, str], int],
    write: Callable[[Path], int],
) -> int:
    match sys.argv[1:]:
        case ["--write"]:
            return write(root)
        case [base] if not base.startswith("-"):
            return check(root, merge_base(root, base))
        case _:
            _ = sys.stderr.write(usage)
            return 2


def command(
    usage: str,
    check: Callable[[Path, str], int],
    *,
    write: Callable[[Path], int],
) -> int:
    toplevel = output("git", "rev-parse", "--show-toplevel", check=True)
    root = Path(toplevel.stdout.decode().strip())
    result = dispatch(root, usage, check=check, write=write)
    if isinstance(result, Err):
        _ = sys.stderr.write(f"{result.error}\n")
        return 2
    return result.value
