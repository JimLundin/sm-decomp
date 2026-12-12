import sys
from pathlib import Path
lazy from collections.abc import Callable, Sequence

from ordered.types import FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.core.game_source import (
    GAME,
    Place,
    added_places,
    report,
    rust_paths,
)
from sm_tools.repository.shell.inventory import output


def git(root: Path, *arguments: str) -> str:
    return output(("git", "-c", "core.quotePath=off", *arguments), root)


def working_files(root: Path) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (path.relative_to(root).as_posix(), path.read_text(encoding="utf-8"))
        for path in sorted((root / GAME).rglob("*.rs"))
    )


def added(root: Path, commit: str) -> FrozenOrderedSet[Place]:
    diff = git(
        root, "diff", "--no-ext-diff", "--no-renames", "-U0", commit, "--", GAME
    )
    others = git(
        root, "ls-files", "-z", "--others", "--exclude-standard", "--", GAME
    )
    new_files = FrozenOrderedDict(
        (path, (root / path).read_text(encoding="utf-8"))
        for path in rust_paths(others)
    )
    return added_places(diff, new_files)


def files_at(root: Path, commit: str) -> FrozenOrderedDict[str, str]:
    listing = git(
        root, "ls-tree", "-r", "-z", "--name-only", commit, "--", GAME
    )
    return FrozenOrderedDict(
        (path, git(root, "show", f"{commit}:{path}"))
        for path in rust_paths(listing)
    )


def file_at(root: Path, commit: str, path: str) -> str | None:
    listed = git(root, "ls-tree", "--name-only", commit, "--", path)
    return git(root, "show", f"{commit}:{path}") if listed else None


def printed(findings: Sequence[str]) -> int:
    text, status = report(findings)
    _ = sys.stdout.write(text)
    return status


def command(
    usage: str, check: Callable[[Path, str], int], write: Callable[[Path], int]
) -> int:
    root = Path(git(Path(), "rev-parse", "--show-toplevel").strip())
    match sys.argv[1:]:
        case ["--write"]:
            return write(root)
        case [base] if not base.startswith("-"):
            return check(root, git(root, "merge-base", base, "HEAD").strip())
        case _:
            _ = sys.stderr.write(usage)
            return 2
