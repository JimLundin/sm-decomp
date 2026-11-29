from dataclasses import dataclass
lazy from collections.abc import Sequence

from ordered import FrozenList

USAGE = """usage: worktree add <branch> <path> <base> | seed | prune [--dry-run] | usage

add: a lane worktree on a new branch, its target/ taking the build of the seed, one worktree at
$SM_SEED_DIR (default $TEMP/sm-seed) built at main the way lanes build. The build is hard-linked
(copied where links fail or with SM_SEED_COPY=1), and the dep-info files cargo rewrites in place
are copied. The lane's tracked files are dated 2000-01-01 and those that differ from the seed's
commit are touched, so only what they feed rebuilds. When a build configuration file differs, such
as a Cargo.toml, Cargo.lock or build.rs, every tracked file is touched, as mtimes restore does.

seed: builds the one seed at origin/main (the root, off-hours).

prune: deletes the target/ of every lane worktree whose branch, or detached head, is on
origin/main (as `git cherry` shows, the test the landing uses), never the main checkout's or
the seed's, and never one with uncommitted changes or a live gate. It names each kept one and
why. --dry-run deletes nothing.

usage: each worktree's target/ size, branch and whether it is on origin/main. A size counts only
the files that no other folder links, which is what deleting it frees.

add refuses a new lane (exit 3) when the free space on its file system, less SM_LANE_RESERVE_GB
(default 20), is under one lane's build, SM_LANE_BUILD_GB (default 20), or when SM_LANE_MAX
(default 12) worktrees already hold a target/. It names the largest prunable targets."""
LOCKS = FrozenList((".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"))
SEEDED = "target/.seeded"
SEED_FOLDER = "sm-seed"
FINGERPRINTS = ".fingerprint"
DEP_INFO = ".d"
GATE = FrozenList(("uv", "run", "--locked", "--project", "tools", "gate"))
SEED_BUILD = FrozenList((
    "cargo",
    "test",
    "-p",
    "game",
    "-p",
    "verify",
    "--no-run",
))


def rewritten_in_place(parts: Sequence[str], suffix: str) -> bool:
    return FINGERPRINTS in parts or suffix == DEP_INFO


def cold(seed: str) -> str:
    return f"worktree: no seed at {seed}; the first build is cold"


def seeded(how: str, commit: str) -> str:
    return f"worktree: {how} the build of seed {commit}"


def seed_built(commit: str, size: str) -> str:
    return f"worktree: seed at {commit}, {size.split(maxsplit=1)[0]}"


GB = 1 << 30
RESERVE_GB = 20
LANE_GB = 20
LANE_MAX = 12


@dataclass(frozen=True, slots=True)
class Checkout:
    path: str
    branch: str | None
    head: str


@dataclass(frozen=True, slots=True)
class Built:
    checkout: Checkout
    has_target: bool
    size: int
    on_main: bool
    held: str | None


def checkouts(listing: str) -> FrozenList[Checkout]:
    found: list[Checkout] = []
    path = head = ""
    branch: str | None = None
    for line in (*listing.splitlines(), ""):
        if line.startswith("worktree "):
            path = line.removeprefix("worktree ")
        elif line.startswith("HEAD "):
            head = line.removeprefix("HEAD ")
        elif line.startswith("branch refs/heads/"):
            branch = line.removeprefix("branch refs/heads/")
        elif not line and path:
            found.append(Checkout(path, branch, head))
            path = head = ""
            branch = None
    return FrozenList(found)


def gigabytes(size: int) -> str:
    return f"{size / GB:.1f} GB"


def prunable(built: Built) -> bool:
    return built.has_target and built.on_main and built.held is None


def refusal(
    free: int, built: Sequence[Built], limits: tuple[int, int, int]
) -> str | None:
    reserve, lane, most = limits
    holding = FrozenList(each for each in built if each.has_target)
    short = free - reserve * GB < lane * GB
    if not short and len(holding) < most:
        return None
    why = (
        f"{gigabytes(free)} free, under the {reserve} GB reserve and a {lane} GB build"
        if short
        else f"{len(holding)} worktrees already hold a target/, the most is {most}"
    )
    candidates = sorted(
        (each for each in holding if prunable(each)),
        key=lambda each: each.size,
        reverse=True,
    )
    named = ", ".join(
        f"{each.checkout.path} ({gigabytes(each.size)})"
        for each in candidates[:5]
    )
    hint = f"; worktree prune frees {named}" if named else ""
    return f"worktree: no new lane: {why}{hint}"


def usage_row(built: Built) -> str:
    branch = built.checkout.branch or f"detached {built.checkout.head[:9]}"
    place = "on main" if built.on_main else "not on main"
    return (
        f"{gigabytes(built.size):>9}  {branch}  {place}  {built.checkout.path}"
    )


def pruned_line(built: Built, *, dry_run: bool) -> str:
    verb = "would remove" if dry_run else "removed"
    return f"{verb} {built.checkout.path}/target ({gigabytes(built.size)})"


def kept_line(built: Built) -> str | None:
    if not built.has_target:
        return None
    if built.held:
        return f"kept {built.checkout.path}/target: {built.held}"
    if not built.on_main:
        return f"kept {built.checkout.path}/target: its branch is not on main"
    return None
