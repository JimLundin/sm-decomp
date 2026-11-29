import re
lazy from collections.abc import Mapping, Sequence

from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

USAGE = """usage: volume [REV]

The code lines of all code that ends up in the app binary, against the 60,000-line ceiling (MODEL
decision 38): crates/app and every crate `cargo tree -p app -e normal,build` lists, counted by scc
(the standards' SCC pin) in each crate's src/, test files (tests/ folders, tests.rs and
<name>_tests.rs) left out. The workspace's other crates follow, outside the total. With REV it
counts that revision too, in a temporary worktree, and prints each crate's change. A report: it
exits 0 above the ceiling."""
CEILING = 60_000
PATH = re.compile(r"\((/[^)]+)\)")
CLEAN = "crates/clean/"
TREE = FrozenList((
    "cargo",
    "tree",
    "--locked",
    "--prefix",
    "none",
    "--format",
    "{p}",
))
BINARY = FrozenList((*TREE, "-p", "app", "-e", "normal,build"))
WORKSPACE = FrozenList((*TREE, "--workspace", "--depth", "0"))
SCC = FrozenList((
    "--no-cocomo",
    "--by-file",
    "--format",
    "csv",
    "--include-ext",
    "rs",
    "--exclude-dir",
    "tests",
    "--not-match",
    r"(^|_)tests\.rs$",
))


def crates(listing: str, root: str) -> FrozenList[str]:
    prefix = root.rstrip("/") + "/"
    found = (
        match.group(1).removeprefix(prefix)
        for line in listing.splitlines()
        if (match := PATH.search(line)) and match.group(1).startswith(prefix)
    )
    return FrozenList(sorted(FrozenOrderedSet(found)))


def counted(
    files: Sequence[tuple[str, int]], directories: Sequence[str]
) -> FrozenOrderedDict[str, int]:
    return FrozenOrderedDict(
        (
            directory,
            sum(
                code
                for path, code in files
                if path.startswith(f"{directory}/src/")
            ),
        )
        for directory in directories
    )


def signed(now: int, was: int) -> str:
    return f"{now - was:+d}"


def row(name: str, now: int, was: int | None) -> str:
    if was is None:
        return f"{name:<37}{now:>9}"
    return f"{name:<37}{was:>9}{now:>9}{signed(now, was):>9}"


def heading(title: str, label: str | None) -> str:
    if label is None:
        return f"{title:<37}{'lines':>9}"
    return f"{title:<37}{label[:9]:>9}{'now':>9}{'change':>9}"


def section(
    now: Mapping[str, int], was: Mapping[str, int] | None
) -> FrozenList[str]:
    earlier: Mapping[str, int] = was or {}
    names: list[str] = sorted(FrozenOrderedSet((*now, *earlier)))
    return FrozenList(
        row(
            name,
            now.get(name, 0),
            None if was is None else earlier.get(name, 0),
        )
        for name in names
    )


def clean(counts: Mapping[str, int]) -> tuple[int, int]:
    mine = [lines for name, lines in counts.items() if name.startswith(CLEAN)]
    return len(mine), sum(mine)


def against(total: int) -> str:
    over = total - CEILING
    side = f"{over:+d} over" if over > 0 else f"{-over} under"
    return f"{total} of {CEILING} ({side})"


def report(
    binary: Mapping[str, int],
    outside: Mapping[str, int],
    before: tuple[str, Mapping[str, int], Mapping[str, int]] | None,
) -> str:
    label, was_binary, was_outside = before or (None, None, None)
    crates_now, clean_now = clean(binary)
    total = sum(binary.values())
    since = (
        f", {signed(total, sum(was_binary.values()))} since {label[:9]}"
        if label is not None and was_binary is not None
        else ""
    )
    return (
        "\n".join((
            heading("in the binary", label),
            *section(binary, was_binary),
            row(
                f"crates/clean ({crates_now} crates)",
                clean_now,
                None if was_binary is None else clean(was_binary)[1],
            ),
            f"engine total {against(total)}{since}",
            "",
            heading("outside the binary", label),
            *section(outside, was_outside),
        ))
        + "\n"
    )
