from pathlib import PurePosixPath
from typing import Final, final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedSequence

SEED_SOURCE_DATE: Final = 946684800
BUILD_CONFIG: Final = FrozenOrderedSet(
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    "rust-toolchain",
    "rust-toolchain.toml",
    "clippy.toml",
    ".clippy.toml",
)
CARGO_CONFIG: Final = FrozenOrderedSet("config", "config.toml")

USAGE: Final = """usage: lane worktree add <branch> <path> <base> (--issue N... | --no-issue)
       | seed | standards | status | usage | prune [--dry-run]

add: a lane worktree on a new branch, its target/ taking the build of the seed, one worktree at
$SM_SEED_DIR (default $TEMP/sm-seed) built at main the way lanes build. The build is hard-linked
(copied where links fail or with SM_SEED_COPY=1), and the dep-info files cargo rewrites in place
are copied. The lane's tracked files are dated 2000-01-01 and those that differ from the seed's
commit are touched, so only what they feed rebuilds. When a build configuration file differs, such
as a Cargo.toml, Cargo.lock or build.rs, every tracked file is touched.
It names the pinned standards checkout under $TEMP/sm-standards.
Before it makes the worktree, it claims the issue each --issue names, one per issue the lane
works on, through the home CLI run in ~/projects: home issue move sm-decomp N status in-progress,
whose flow refuses an issue with an open blocker, then home issue assign sm-decomp N. A failed
claim prints CLAIM FAILED with home's reason and the commands, and stops add.
--no-issue starts a lane no issue owns, such as a landing.

standards: fetch and print the pinned standards path for the current checkout.

seed: the root builds the shared seed at origin/main while lane setup and tests are idle.

usage: shows each worktree's target/ size, landing status and space prune can reclaim. Sizes
include shared files. Reclaimable space counts only the files this target/ alone holds.

prune: deletes target/ when the lane has landed or its tracked origin branch was deleted.
It keeps the main checkout, seeds and lanes with uncommitted changes or a held gate lock.
A seed is the worktree at the seed path or any worktree whose target/.seeded exists.
Refresh origin with pruning to see deleted remote branches. --dry-run deletes nothing.

A branch has landed when it has commits past the commit its reflog shows it created at and
each one's author, date and subject is on origin/main, the test the landing uses to skip what it
already picked, so a commit the root fixed at landing counts. A detached head has landed when it
is on origin/main.

status: one row per lane worktree: its branch, the issues add claimed for it (or "no issue"),
its last activity (its head commit's time or the newest uncommitted file it holds) and its
marks. A lane that has not landed and is quiet past SM_LANE_CHECK_IN minutes (default 30) is SILENT; uncommitted files, or
commits origin lacks, mark it DIRTY, so a lane that stopped with work only it holds shows on
every pass.

add refuses a new lane (exit 3) when the free space on its file system, less SM_LANE_RESERVE_GB
(default 20), is under one lane's build, SM_LANE_BUILD_GB (default 20), or when SM_LANE_MAX
(default 12) worktrees already hold a target/. It names the largest prunable targets."""
LOCKS: Final = FrozenList(
    ".cargo-lock",
    ".cargo-build-lock",
    ".cargo-artifact-lock",
)
SEEDED: Final = "target/.seeded"
SEED_FOLDER: Final = "sm-seed"
FINGERPRINTS: Final = ".fingerprint"
DEP_INFO: Final = ".d"
SEED_BUILD: Final = FrozenList(
    "cargo",
    "test",
    "-p",
    "game",
    "-p",
    "verify",
    "--no-run",
)


def rewritten_in_place(parts: OrderedSequence[str], *, suffix: str) -> bool:
    return FINGERPRINTS in parts or suffix == DEP_INFO


def cold(seed: str) -> str:
    return f"worktree: no seed at {seed}; the first build is cold"


def seeded(how: str, *, commit: str) -> str:
    return f"worktree: {how} the build of seed {commit}"


def seed_built(commit: str, *, size: str) -> str:
    fields = size.split()
    measured = next(iter(fields), "")
    return f"worktree: seed at {commit}, {measured}"


GB: Final = 1 << 30
RESERVE_GB: Final = 20
LANE_GB: Final = 20
LANE_MAX: Final = 12
CHECK_IN: Final = 30
MINUTE: Final = 60
GH_SECONDS: Final = 120
ISSUES_FILE: Final = "sm-issues"
ADD_LOCK: Final = "sm-worktree-add.lock"
HOME_PROJECT: Final = "sm-decomp"
ACTIVE: Final = "in-progress"
NO_ISSUE: Final = "--no-issue"
ISSUE: Final = "--issue"


@final
@record
class Checkout:
    path: PurePosixPath
    branch: str | None
    head: str


@final
@record
class Lane:
    checkout: Checkout
    landed: bool
    uncommitted: bool
    unpushed: int
    last: float | None
    issues: FrozenList[int]


def checkouts(listing: str) -> Iterator[Checkout]:
    for entry in listing.split("\0\0")[:-1]:
        fields = FrozenList.of(entry.split("\0"))
        if (checkout := listed_checkout(fields)) is not None:
            yield checkout


def field_value(fields: OrderedSequence[str], *, prefix: str) -> str | None:
    return next(
        (
            field.removeprefix(prefix)
            for field in reversed(fields)
            if field.startswith(prefix)
        ),
        None,
    )


def listed_checkout(fields: OrderedSequence[str]) -> Checkout | None:
    path = field_value(fields, prefix="worktree ")
    if not path:
        return None
    return Checkout(
        path=PurePosixPath(path),
        branch=field_value(fields, prefix="branch refs/heads/"),
        head=field_value(fields, prefix="HEAD ") or "",
    )


def issue_number(pair: OrderedSequence[str]) -> int | None:
    match pair:
        case [flag, value] if (
            flag == ISSUE and value.isascii() and value.isdecimal()
        ):
            return int(value)
        case _:
            return None


def claims_of(flags: OrderedSequence[str]) -> FrozenList[int] | None:
    if FrozenList.of(flags) == (NO_ISSUE,):
        return FrozenList()
    if not flags or len(flags) % 2:
        return None
    pairs = FrozenList.of(
        flags[index : index + 2] for index in range(0, len(flags), 2)
    )
    numbers = FrozenList.of(
        number
        for number in (issue_number(FrozenList.of(pair)) for pair in pairs)
        if number is not None
    )
    if len(numbers) != len(pairs) or not all(numbers):
        return None
    claimed = FrozenOrderedSet.of(numbers)
    return FrozenList.of(claimed)


def recorded(text: str) -> Iterator[int]:
    return (int(line) for line in text.split() if line.isdigit())


def claim_commands(number: int) -> FrozenList[FrozenList[str]]:
    issue = ("home", "issue")
    return FrozenList(
        FrozenList(
            *issue,
            "move",
            HOME_PROJECT,
            str(number),
            "status",
            ACTIVE,
        ),
        FrozenList(*issue, "assign", HOME_PROJECT, str(number)),
    )


def claimed(number: int) -> str:
    return (
        f"worktree: claimed #{number}: assigned to you, {ACTIVE} on the board"
    )


def claim_failed(number: int, *, reason: str) -> str:
    by_hand = " && ".join(
        " ".join(command) for command in claim_commands(number)
    )
    return (
        f"worktree: CLAIM FAILED for #{number}: {reason}. Claim it by hand:"
        f" cd ~/projects && {by_hand}"
    )


def gigabytes(size: int) -> str:
    return f"{size / GB:.1f} GB"


@final
@record
class BuildUsage:
    checkout: Checkout
    landed: bool
    size: int
    reclaimable: int | None


def branch_name(checkout: Checkout) -> str:
    return checkout.branch or f"detached {checkout.head[:9]}"


def usage_row(build: BuildUsage) -> str:
    on_main = "yes" if build.landed else "no"
    free = (
        gigabytes(build.reclaimable) if build.reclaimable is not None else "-"
    )
    return (
        f"{gigabytes(build.size):>12}  {on_main:>7}  {free:>12}  "
        f"{branch_name(build.checkout)}  {build.checkout.path}"
    )


def reclaimable(build: BuildUsage) -> int:
    return build.reclaimable or 0


@final
@record
class Limits:
    reserve: int
    lane: int
    most: int


def short_of(free: int, *, builds: int, limits: Limits) -> str | None:
    if free - limits.reserve * GB < limits.lane * GB:
        return f"{gigabytes(free)} free, under the {limits.reserve} GB reserve and a {limits.lane} GB build"
    if builds >= limits.most:
        return f"{builds} worktrees already hold a target/, the most is {limits.most}"
    return None


def refusal(reason: str, *, builds: OrderedSequence[BuildUsage]) -> str:
    candidates = sorted(
        (build for build in builds if build.reclaimable is not None),
        key=reclaimable,
        reverse=True,
    )
    named = ", ".join(
        f"{build.checkout.path} ({gigabytes(reclaimable(build))})"
        for build in candidates
    )
    hint = f"; lane worktree prune frees the builds of {named}" if named else ""
    return f"worktree: no new lane: {reason}{hint}"


def age(seconds: float) -> str:
    minutes = int(seconds // MINUTE)
    if minutes < MINUTE:
        return f"{minutes}m"
    return f"{minutes // MINUTE}h{minutes % MINUTE:02d}m"


def status_row(lane: Lane, *, now: float, check_in: int) -> str:
    branch = branch_name(lane.checkout)
    quiet = now - lane.last if lane.last is not None else None
    seen = age(quiet) if quiet is not None else "never"
    marks = (
        "landed" if lane.landed else "",
        "SILENT"
        if not lane.landed and (quiet is None or quiet > check_in * MINUTE)
        else "",
        "DIRTY: uncommitted changes" if lane.uncommitted else "",
        f"DIRTY: {lane.unpushed} commits origin lacks" if lane.unpushed else "",
    )
    owned = " ".join(f"#{number}" for number in lane.issues) or "no issue"
    parts = (branch, owned, seen, *marks, str(lane.checkout.path))
    return "  ".join(part for part in parts if part)


def pruned_line(checkout: Checkout, *, size: int, dry_run: bool) -> str:
    verb = "would remove" if dry_run else "removed"
    return f"{verb} {checkout.path}/target ({gigabytes(size)})"


def configures_build(name: str) -> bool:
    path = PurePosixPath(name)
    return path.name in BUILD_CONFIG or (
        path.parent.name == ".cargo" and path.name in CARGO_CONFIG
    )
