import sys
from pathlib import Path
from typing import Final
lazy from collections.abc import Callable, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.lane.core.prereview import Added, added_lines
from sm_tools.shell.process import CommandError, checked

RUST: Final = ".rs"
DIFF: Final = ("diff", "--no-ext-diff", "--no-renames")
UNTRACKED: Final = ("ls-files", "-z", "--others", "--exclude-standard", "--")


def git(root: Path, *arguments: str) -> str:
    return checked(
        ("git", "-c", "core.quotePath=off", *arguments), cwd=root
    ).decode()


def merge_base(root: Path, base: str) -> str:
    return git(root, "merge-base", base, "HEAD").strip()


def untracked(root: Path, folders: Sequence[str]) -> FrozenList[str]:
    listed = git(root, *UNTRACKED, *folders)
    return FrozenList(path for path in listed.split("\0") if path)


def added(root: Path, base: str, folders: Sequence[str]) -> FrozenList[Added]:
    diff = git(root, *DIFF, "--no-color", "-U0", base, "--", *folders)
    new = (
        Added(path, number, line)
        for path in untracked(root, folders)
        for number, line in enumerate(
            (root / path).read_text(encoding="utf-8").splitlines(), start=1
        )
    )
    return FrozenList(
        line for line in (*added_lines(diff), *new) if line.path.endswith(RUST)
    )


def changed_paths(root: Path, base: str, folder: str) -> FrozenOrderedSet[str]:
    changed = git(
        root, *DIFF, "--name-only", "-z", "--diff-filter=d", base, "--", folder
    )
    paths = (*changed.split("\0"), *untracked(root, (folder,)))
    return FrozenOrderedSet(sorted(path for path in paths if path))


def batch(output: bytes, count: int) -> FrozenList[str]:
    texts: list[str] = []
    rest = output
    for _ in range(count):
        header, _, rest = rest.partition(b"\n")
        _, _, length = header.rpartition(b" ")
        size = int(length)
        texts.append(rest[:size].decode("utf-8", errors="replace"))
        rest = rest[size + 1 :]
    return FrozenList(texts)


def files_at(
    root: Path, commit: str, folders: Sequence[str]
) -> FrozenOrderedDict[str, str]:
    listed = git(
        root, "ls-tree", "-r", "-z", "--name-only", commit, "--", *folders
    )
    paths = FrozenList(
        path for path in listed.split("\0") if path.endswith(RUST)
    )
    request = "".join(f"{commit}:{path}\n" for path in paths).encode()
    output = checked(("git", "cat-file", "--batch"), cwd=root, stdin=request)
    return FrozenOrderedDict(zip(paths, batch(output, len(paths)), strict=True))


def file_at(root: Path, commit: str, path: str) -> str | None:
    if not git(root, "ls-tree", "--name-only", commit, "--", path):
        return None
    return git(root, "show", f"{commit}:{path}")


def base_argument() -> str | None:
    match sys.argv[1:]:
        case [base]:
            return base
        case _:
            return None


def run_check(name: str, check: Callable[[Path, str], FrozenList[str]]) -> int:
    base = base_argument()
    if base is None:
        _ = sys.stderr.write(f"usage: {name} BASE\n")
        return 2
    try:
        found = check(Path(), base)
    except (OSError, UnicodeDecodeError, CommandError) as error:
        _ = sys.stderr.write(f"{name}: {error}\n")
        return 2
    _ = sys.stdout.writelines(f"{line}\n" for line in found)
    return int(bool(found))
