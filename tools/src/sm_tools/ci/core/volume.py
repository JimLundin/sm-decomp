import re
lazy from collections.abc import Mapping, Sequence

from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

USAGE = """usage: volume [REV]

The code lines of all code that ends up in the app binary (MODEL decision 38): crates/app and
every crate `cargo tree -p app -e normal,build` lists, counted by scc in each crate's src/, test
files (tests/ folders, tests.rs and <name>_tests.rs) left out. With REV it counts that revision
too, in a temporary worktree, and prints each crate's change and the engine's. A report: it
exits 0 whatever the change. It refuses an scc other than the standards' SCC pin, a set
without crates/app and a failed command, naming the cause, and exits 1."""
APP = "crates/app"
PIN = re.compile(r"^SCC=(\S+)$", re.MULTILINE)
PATH = re.compile(r"\((/[^)]+)\)")
CHANGE = re.compile(r"^engine change ([+-]\d+) since \S+$", re.MULTILINE)
CLEAN = "crates/clean/"
BINARY = FrozenList((
    "cargo",
    "tree",
    "--locked",
    "--prefix",
    "none",
    "--format",
    "{p}",
    "-p",
    "app",
    "-e",
    "normal,build",
))
WORKTREE = FrozenList(("git", "worktree", "add", "-q", "--detach"))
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


def pinned(tools_env: str) -> str | None:
    found = PIN.search(tools_env)
    return found.group(1) if found else None


def wrong_scc(version: str, pin: str | None) -> str | None:
    words = version.split()
    found = words[-1] if words else "missing"
    if pin is not None and found == pin:
        return None
    return (
        f"volume: scc {found} on PATH, but the standards pin SCC={pin};"
        " install the pin as BUILDING says"
    )


def no_app(binary: Sequence[str], root: str) -> str | None:
    if APP in binary:
        return None
    return f"volume: cargo tree lists no {APP} under {root}"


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


def heading(label: str | None) -> str:
    title = "in the binary"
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


def report(
    binary: Mapping[str, int], before: tuple[str, Mapping[str, int]] | None
) -> str:
    label, was_binary = before or (None, None)
    crates_now, clean_now = clean(binary)
    total = sum(binary.values())
    engine = (
        f"engine change {signed(total, sum(was_binary.values()))} since {label[:9]}"
        if label is not None and was_binary is not None
        else f"engine total {total}"
    )
    return (
        "\n".join((
            heading(label),
            *section(binary, was_binary),
            row(
                f"crates/clean ({crates_now} crates)",
                clean_now,
                None if was_binary is None else clean(was_binary)[1],
            ),
            engine,
        ))
        + "\n"
    )


def change(text: str) -> int | None:
    found = CHANGE.search(text)
    return int(found.group(1)) if found else None
