import sys
from itertools import accumulate, islice
from pathlib import Path
from typing import Final, Protocol, final
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record

from sm_tools.lane.core.prereview import Added, added_lines
from sm_tools.shell.process import CommandError, checked

RUST: Final = ".rs"
DIFF: Final = ("diff", "--no-ext-diff", "--no-renames")
UNTRACKED: Final = ("ls-files", "-z", "--others", "--exclude-standard", "--")


def git(root: Path, *arguments: str) -> str:
    return checked(
        ("git", "-c", "core.quotePath=off", *arguments), cwd=root
    ).decode()


def merge_base(root: Path, *, base: str) -> str:
    return git(root, "merge-base", base, "HEAD").strip()


def untracked(root: Path, *, folders: Sequence[str]) -> FrozenList[str]:
    listed = git(root, *UNTRACKED, *folders)
    return FrozenList(path for path in listed.split("\0") if path)


def added(
    root: Path, *, base: str, folders: Sequence[str]
) -> FrozenList[Added]:
    diff = git(root, *DIFF, "--no-color", "-U0", base, "--", *folders)
    new = (
        Added(path=path, number=number, line=line)
        for path in untracked(root, folders=folders)
        for number, line in enumerate(
            (root / path).read_text(encoding="utf-8").splitlines(), start=1
        )
    )
    return FrozenList(
        line for line in (*added_lines(diff), *new) if line.path.endswith(RUST)
    )


def changed_paths(
    root: Path, *, base: str, folder: str
) -> FrozenOrderedSet[str]:
    changed = git(
        root, *DIFF, "--name-only", "-z", "--diff-filter=d", base, "--", folder
    )
    paths = (*changed.split("\0"), *untracked(root, folders=(folder,)))
    return FrozenOrderedSet(sorted(path for path in paths if path))


@final
@record
class BatchEntry:
    path: str
    text: str
    rest: bytes


def next_entry(previous: BatchEntry, path: str) -> BatchEntry:
    header, _newline, body = previous.rest.partition(b"\n")
    _object, _space, length = header.rpartition(b" ")
    size = int(length)
    return BatchEntry(
        path=path,
        text=body[:size].decode("utf-8", errors="replace"),
        rest=body[size + 1 :],
    )


def batch(
    output: bytes, *, paths: Sequence[str]
) -> FrozenOrderedDict[str, str]:
    entries = accumulate(
        paths, next_entry, initial=BatchEntry(path="", text="", rest=output)
    )
    return FrozenOrderedDict(
        (entry.path, entry.text) for entry in islice(entries, 1, None)
    )


def files_at(
    root: Path, *, commit: str, folders: Sequence[str]
) -> FrozenOrderedDict[str, str]:
    listed = git(
        root, "ls-tree", "-r", "-z", "--name-only", commit, "--", *folders
    )
    paths = FrozenList(
        path for path in listed.split("\0") if path.endswith(RUST)
    )
    request = "".join(f"{commit}:{path}\n" for path in paths).encode()
    output = checked(("git", "cat-file", "--batch"), cwd=root, stdin=request)
    return batch(output, paths=paths)


def file_at(root: Path, *, commit: str, path: str) -> str | None:
    if not git(root, "ls-tree", "--name-only", commit, "--", path):
        return None
    return git(root, "show", f"{commit}:{path}")


def base_argument() -> str | None:
    match sys.argv[1:]:
        case [base]:
            return base
        case _:
            return None


class Check(Protocol):
    def __call__(self, root: Path, /, *, base: str) -> FrozenList[str]: ...


def run_check(name: str, *, check: Check) -> int:
    base = base_argument()
    if base is None:
        _ = sys.stderr.write(f"usage: {name} BASE\n")
        return 2
    try:
        found = check(Path(), base=base)
    except (OSError, UnicodeDecodeError, CommandError) as error:
        _ = sys.stderr.write(f"{name}: {error}\n")
        return 2
    _ = sys.stdout.writelines(f"{line}\n" for line in found)
    return int(bool(found))
