import re
from pathlib import PurePosixPath
from re import MULTILINE
from typing import Final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from std.collections import (
    OrderedMapping,
    ReadableMapping,
    ReadableSequence,
)

lazy from sm_tools.repository.core.files import File

USAGE: Final = """usage: volume [REV]

The code lines of all code that ends up in the app binary (MODEL decision 38): crates/app and
every workspace crate it reaches through normal and build dependencies in Cargo's resolved graph, counted by scc in each crate's src/, test
files (tests/ folders, tests.rs and <name>_tests.rs) left out. With REV it counts that revision
too, in a temporary worktree, and prints each crate's change and the engine's. A report: it
exits 0 whatever the change. It refuses an scc other than the standards' SCC pin, a set
without crates/app and a failed command, naming the cause, and exits 1."""
APP: Final = "crates/app"
CHANGE: Final = re.compile(r"^engine change ([+-]\d+) since \S+$", MULTILINE)
CLEAN: Final = "crates/clean/"
WORKTREE: Final = FrozenList(("git", "worktree", "add", "-q", "--detach"))


def crates(paths: ReadableSequence[str | None]) -> FrozenList[str]:
    found = (path for path in paths if path and not path.startswith("/"))
    return FrozenList(sorted(FrozenOrderedSet(found)))


def no_app(binary: ReadableSequence[str], *, root: str) -> str | None:
    if APP in binary:
        return None
    return f"volume: Cargo's graph reaches no {APP} under {root}"


def rust_source_lines(file: File) -> tuple[str, int] | None:
    if (
        file.role == "src"
        and file.language == "Rust"
        and file.crate
        and file.counts
    ):
        return file.crate.path.as_posix(), file.counts.code
    return None


def counted(
    files: ReadableMapping[PurePosixPath, File],
    *,
    directories: ReadableSequence[str],
) -> OrderedMapping[str, int]:
    lines = FrozenList(
        found
        for file in files.values()
        if (found := rust_source_lines(file)) is not None
    )
    return FrozenOrderedDict(
        (directory, sum(code for path, code in lines if path == directory))
        for directory in directories
    )


def signed(now: int, *, was: int) -> str:
    return f"{now - was:+d}"


def row(name: str, *, now: int, was: int | None) -> str:
    if was is None:
        return f"{name:<37}{now:>9}"
    return f"{name:<37}{was:>9}{now:>9}{signed(now, was=was):>9}"


def heading(label: str | None) -> str:
    title = "in the binary"
    if label is None:
        return f"{title:<37}{'lines':>9}"
    return f"{title:<37}{label[:9]:>9}{'now':>9}{'change':>9}"


def section(
    now: ReadableMapping[str, int], *, was: ReadableMapping[str, int] | None
) -> Iterator[str]:
    earlier: ReadableMapping[str, int] = was or FrozenOrderedDict[str, int]()
    names = FrozenList(sorted(FrozenOrderedSet((*now, *earlier))))
    return (
        row(
            name,
            now=now.get(name, 0),
            was=earlier.get(name, 0) if was is not None else None,
        )
        for name in names
    )


def clean_lines(counts: ReadableMapping[str, int] | None) -> int | None:
    if counts is None:
        return None
    _, lines = clean(counts)
    return lines


def clean(counts: ReadableMapping[str, int]) -> tuple[int, int]:
    mine = FrozenList(
        lines for name, lines in counts.items() if name.startswith(CLEAN)
    )
    return len(mine), sum(mine)


def report(
    binary: ReadableMapping[str, int],
    *,
    before: tuple[str, ReadableMapping[str, int]] | None,
) -> str:
    label, was_binary = before or (None, None)
    crates_now, clean_now = clean(binary)
    total = sum(binary.values())
    engine = (
        f"engine change {signed(total, was=sum(was_binary.values()))} since {label[:9]}"
        if label is not None and was_binary is not None
        else f"engine total {total}"
    )
    return (
        "\n".join((
            heading(label),
            *section(binary, was=was_binary),
            row(
                f"crates/clean ({crates_now} crates)",
                now=clean_now,
                was=clean_lines(was_binary),
            ),
            engine,
        ))
        + "\n"
    )


def change(text: str) -> int | None:
    found = CHANGE.search(text)
    return int(found.group(1)) if found else None
