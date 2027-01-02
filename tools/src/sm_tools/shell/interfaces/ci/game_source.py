import sys
from pathlib import Path
from subprocess import CalledProcessError
lazy from collections.abc import Callable

from std.collections import FrozenList, FrozenOrderedSet
from std.result import Err, catching
lazy from std.collections import OrderedMapping, OrderedSequence, OrderedSet

from sm_tools.core.ci.game_source import GAME, Place, report
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces import changes
from sm_tools.shell.interfaces.changes import merge_base
from sm_tools.shell.interfaces.sources import rust_sources


def working_files(root: Path) -> OrderedMapping[str, str]:
    return rust_sources(
        root,
        FrozenList(GAME),
    )


def files_at(root: Path, commit: str) -> OrderedMapping[str, str]:
    return changes.files_at(
        root,
        commit=commit,
        folders=FrozenList(GAME),
    )


def added(root: Path, commit: str) -> OrderedSet[Place]:
    return FrozenOrderedSet.of(
        (str(line.path), line.number)
        for line in changes.added(
            root,
            base=commit,
            folders=FrozenList(GAME),
        )
    )


def printed(findings: OrderedSequence[str]) -> int:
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
    match result := dispatch(root, usage, check=check, write=write):
        case Err():
            _ = sys.stderr.write(f"{result.error}\n")
            return 2
        case _:
            return result.value
