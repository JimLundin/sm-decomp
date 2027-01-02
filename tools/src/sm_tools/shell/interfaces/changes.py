import sys
from itertools import chain
from pathlib import Path, PurePosixPath
from subprocess import CalledProcessError
from typing import Final, assert_never, final
lazy from collections.abc import Callable, Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
)
from std.record import record
from std.result import Err, Ok, catching

from sm_tools.core.lane.prereview import Added, added_lines
from sm_tools.shell.application.io import read_text
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.git import git

RUST: Final = ".rs"
DIFF: Final = ("diff", "--no-ext-diff", "--no-renames")
UNTRACKED: Final = ("ls-files", "-z", "--others", "--exclude-standard", "--")


def merge_base(root: Path, base: str) -> str:
    base_commit = git(str(root), "merge-base", base, "HEAD")
    base_commit.check_returncode()
    return base_commit.stdout.strip()


def untracked(root: Path, folders: OrderedSequence[str]) -> Iterator[str]:
    listed = output("git", *UNTRACKED, *folders, cwd=root, check=True)
    return (path for path in listed.stdout.decode().split("\0") if path)


def added(
    root: Path,
    *,
    base: str,
    folders: OrderedSequence[str],
) -> Iterator[Added]:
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
        cwd=root,
        check=True,
    )
    new = (
        Added(path=PurePosixPath(path), number=number, line=line)
        for path in untracked(root, folders)
        for number, line in enumerate(
            read_text(root / path).splitlines(), start=1
        )
    )
    changed_lines = added_lines(diff.stdout.decode())
    return (
        line
        for line in chain(changed_lines, new)
        if str(line.path).endswith(RUST)
    )


def changed_paths(
    root: Path,
    base: str,
    *,
    folder: str,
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
        cwd=root,
        check=True,
    )
    paths = (
        *changed.stdout.decode().split("\0"),
        *untracked(
            root,
            FrozenList(folder),
        ),
    )
    return FrozenOrderedSet.of(sorted(path for path in paths if path))


@final
@record
class BatchEntry:
    text: str
    rest: bytes


def next_entry(previous: BatchEntry) -> BatchEntry:
    header, _, body = previous.rest.partition(b"\n")
    *_, length = header.rpartition(b" ")
    size = int(length)
    return BatchEntry(
        text=body[:size].decode("utf-8", errors="replace"),
        rest=body[size + 1 :],
    )


def batch(
    output: bytes,
    *,
    git_names: OrderedSequence[str],
) -> OrderedMapping[str, str]:
    entry = BatchEntry(text="", rest=output)
    return FrozenOrderedDict.of_pairs(
        (path, (entry := next_entry(entry)).text) for path in git_names
    )


def files_at(
    root: Path,
    *,
    commit: str,
    folders: OrderedSequence[str],
) -> OrderedMapping[str, str]:
    listed = output(
        "git",
        "ls-tree",
        "-r",
        "-z",
        "--name-only",
        commit,
        "--",
        *folders,
        cwd=root,
        check=True,
    )
    paths = FrozenList.of(
        path
        for path in listed.stdout.decode().split("\0")
        if path.endswith(RUST)
    )
    request = "".join(f"{commit}:{path}\n" for path in paths).encode()
    blobs = output(
        "git", "cat-file", "--batch", cwd=root, stdin=request, check=True
    )
    return batch(blobs.stdout, git_names=paths)


def file_at(root: Path, commit: str, *, git_name: str) -> bytes | None:
    listed = git(
        str(root),
        "-c",
        "core.quotePath=off",
        "ls-tree",
        "--name-only",
        commit,
        "--",
        git_name,
    )
    listed.check_returncode()
    if not listed.stdout:
        return None
    blob = output("git", "show", f"{commit}:{git_name}", cwd=root, check=True)
    return blob.stdout


def base_argument() -> str | None:
    match sys.argv[1:]:
        case [base]:
            return base
        case _:
            return None


def run_check(
    name: str,
    check: Callable[[Path, str], OrderedSequence[str]],
) -> int:
    base = base_argument()
    if base is None:
        _ = sys.stderr.write(f"usage: {name} BASE\n")
        return 2
    match result := catching(OSError, UnicodeDecodeError, CalledProcessError)(
        check
    )(Path(), base):
        case Ok(found):
            _ = sys.stdout.writelines(f"{line}\n" for line in found)
            return int(bool(found))
        case Err(error):
            _ = sys.stderr.write(f"{name}: {error}\n")
            return 2
        case _:
            assert_never(result)
