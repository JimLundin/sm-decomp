import sys
from itertools import accumulate, islice
from pathlib import Path
from subprocess import CalledProcessError
from typing import Final, final
lazy from collections.abc import Callable, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record

from sm_tools.lane.core.prereview import Added, added_lines
from sm_tools.shell.git import git
from sm_tools.shell.process import output

RUST: Final = ".rs"
DIFF: Final = ("diff", "--no-ext-diff", "--no-renames")
UNTRACKED: Final = ("ls-files", "-z", "--others", "--exclude-standard", "--")


def merge_base(root: Path, base: str) -> str:
    base_commit = git(str(root), "merge-base", base, "HEAD")
    base_commit.check_returncode()
    return base_commit.stdout.strip()


def untracked(root: Path, folders: Sequence[str]) -> FrozenList[str]:
    listed = output("git", *UNTRACKED, *folders, cwd=str(root), check=True)
    return FrozenList(
        path for path in listed.stdout.decode().split("\0") if path
    )


def added(
    root: Path, *, base: str, folders: Sequence[str]
) -> FrozenList[Added]:
    diff = output(
        "git",
        "-c",
        "core.quotePath=off",
        *DIFF,
        "--no-color",
        "-U0",
        base,
        "--",
        *folders,
        cwd=str(root),
        check=True,
    )
    new = (
        Added(path=path, number=number, line=line)
        for path in untracked(root, folders)
        for number, line in enumerate(
            (root / path).read_text(encoding="utf-8").splitlines(), start=1
        )
    )
    return FrozenList(
        line
        for line in (*added_lines(diff.stdout.decode()), *new)
        if line.path.endswith(RUST)
    )


def changed_paths(
    root: Path, base: str, *, folder: str
) -> FrozenOrderedSet[str]:
    changed = output(
        "git",
        *DIFF,
        "--name-only",
        "-z",
        "--diff-filter=d",
        base,
        "--",
        folder,
        cwd=str(root),
        check=True,
    )
    paths = (*changed.stdout.decode().split("\0"), *untracked(root, (folder,)))
    return FrozenOrderedSet(sorted(path for path in paths if path))


@final
@record
class BatchEntry:
    path: str
    text: str
    rest: bytes


def next_entry(previous: BatchEntry, path: str) -> BatchEntry:
    header, _, body = previous.rest.partition(b"\n")
    *_, length = header.rpartition(b" ")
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
    listed = output(
        "git",
        "ls-tree",
        "-r",
        "-z",
        "--name-only",
        commit,
        "--",
        *folders,
        cwd=str(root),
        check=True,
    )
    paths = FrozenList(
        path
        for path in listed.stdout.decode().split("\0")
        if path.endswith(RUST)
    )
    request = "".join(f"{commit}:{path}\n" for path in paths).encode()
    blobs = output(
        "git", "cat-file", "--batch", cwd=str(root), stdin=request, check=True
    )
    return batch(blobs.stdout, paths=paths)


def file_at(root: Path, commit: str, *, path: str) -> bytes | None:
    listed = git(
        str(root),
        "-c",
        "core.quotePath=off",
        "ls-tree",
        "--name-only",
        commit,
        "--",
        path,
    )
    listed.check_returncode()
    if not listed.stdout:
        return None
    blob = output("git", "show", f"{commit}:{path}", cwd=str(root), check=True)
    return blob.stdout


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
    except (OSError, UnicodeDecodeError, CalledProcessError) as error:
        _ = sys.stderr.write(f"{name}: {error}\n")
        return 2
    _ = sys.stdout.writelines(f"{line}\n" for line in found)
    return int(bool(found))
