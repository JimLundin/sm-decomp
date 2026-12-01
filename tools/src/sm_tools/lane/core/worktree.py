from dataclasses import dataclass
lazy from collections.abc import Sequence

from ordered import FrozenList


@dataclass(frozen=True, slots=True)
class DependencyPin:
    rev: str


@dataclass(frozen=True, slots=True)
class UvSources:
    ordered: DependencyPin


@dataclass(frozen=True, slots=True)
class UvConfig:
    sources: UvSources


@dataclass(frozen=True, slots=True)
class StandardsPins:
    rust: str


@dataclass(frozen=True, slots=True)
class SmToolsConfig:
    standards: StandardsPins


@dataclass(frozen=True, slots=True)
class ToolConfig:
    uv: UvConfig
    sm_tools: SmToolsConfig | None = None


@dataclass(frozen=True, slots=True)
class Pyproject:
    tool: ToolConfig


USAGE = """usage: worktree add <branch> <path> <base> (--issue N... [--unblocked REASON] | --no-issue)
       | seed | standards | status | usage | prune [--dry-run]

add: a lane worktree on a new branch, its target/ taking the build of the seed, one worktree at
$SM_SEED_DIR (default $TEMP/sm-seed) built at main the way lanes build. The build is hard-linked
(copied where links fail or with SM_SEED_COPY=1), and the dep-info files cargo rewrites in place
are copied. The lane's tracked files are dated 2000-01-01 and those that differ from the seed's
commit are touched, so only what they feed rebuilds. When a build configuration file differs, such
as a Cargo.toml, Cargo.lock or build.rs, every tracked file is touched, as mtimes restore does.
It names the Rust and Python standards checkouts under $TEMP/sm-standards.
It claims the issue each --issue names, one per issue the lane works on: it assigns the issue to
the gh account (@me) and sets its Status on the sm-decomp board to In progress. Before creating
the worktree, add checks every issue's blocked-by links. An open blocker or a failed check stops
add. --unblocked REASON allows open blockers and prints the reason for the coordination log.
A failure to assign the issue or set its Status prints CLAIM FAILED and leaves the worktree in
place. --no-issue starts a lane no issue owns, such as a landing.

standards: fetch and print the Rust and Python runner paths for the current checkout.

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
LOCKS = FrozenList((".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"))
SEEDED = "target/.seeded"
SEED_FOLDER = "sm-seed"
FINGERPRINTS = ".fingerprint"
DEP_INFO = ".d"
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
CHECK_IN = 30
MINUTE = 60
GH_SECONDS = 120
ISSUES_FILE = "sm-issues"
GATE_PID = "gate.pid"
ADD_LOCK = "sm-worktree-add.lock"
BOARD_OWNER = "JimLundin"
BOARD_NUMBER = "1"
BOARD_ID = "PVT_kwHOBXamYs4BtuOi"
STATUS_FIELD = "PVTSSF_lAHOBXamYs4BtuOizhr2SXA"
IN_PROGRESS = "c447b4f3"
NO_ISSUE = "--no-issue"
ISSUE = "--issue"
UNBLOCKED = "--unblocked"


@dataclass(frozen=True, slots=True)
class Checkout:
    path: str
    branch: str | None
    head: str


@dataclass(frozen=True, slots=True)
class Lane:
    checkout: Checkout
    landed: bool
    uncommitted: bool
    unpushed: int
    last: float | None
    issues: FrozenList[int]


def checkouts(listing: str) -> FrozenList[Checkout]:
    found: list[Checkout] = []
    path = head = ""
    branch: str | None = None
    for line in listing.split("\0"):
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


@dataclass(frozen=True, slots=True)
class LaneClaims:
    issues: FrozenList[int]
    reason: str | None = None


def claims_of(flags: Sequence[str]) -> LaneClaims | None:
    if tuple(flags) == (NO_ISSUE,):
        return LaneClaims(FrozenList())
    if not flags or len(flags) % 2:
        return None
    numbers: list[int] = []
    reason = None
    for flag, value in zip(flags[::2], flags[1::2], strict=True):
        if flag == ISSUE and value.isascii() and value.isdecimal():
            numbers.append(int(value))
        elif (
            flag == UNBLOCKED
            and reason is None
            and value.strip()
            and value not in {ISSUE, NO_ISSUE, UNBLOCKED}
        ):
            reason = value
        else:
            return None
    if not numbers or not all(numbers):
        return None
    return LaneClaims(FrozenList(dict.fromkeys(numbers)), reason)


def recorded(text: str) -> FrozenList[int]:
    return FrozenList(int(line) for line in text.split() if line.isdigit())


def item_query(number: int) -> str:
    return f".items[] | select(.content.number == {number}) | .id"


def claimed(number: int) -> str:
    return f"worktree: claimed #{number}: assigned to you, In progress on the board"


def claim_failed(number: int, reason: str) -> str:
    return (
        f"worktree: CLAIM FAILED for #{number}: {reason}. Claim it by hand:"
        f" gh issue edit {number} --add-assignee @me, then set its board Status"
        " to In progress (docs/cleanroom/PROCESS.md, the sm-decomp board)"
    )


def gigabytes(size: int) -> str:
    return f"{size / GB:.1f} GB"


@dataclass(frozen=True, slots=True)
class BuildUsage:
    checkout: Checkout
    landed: bool
    size: int
    reclaimable: int | None


def branch_name(checkout: Checkout) -> str:
    return checkout.branch or f"detached {checkout.head[:9]}"


def usage_row(build: BuildUsage) -> str:
    on_main = "yes" if build.landed else "no"
    free = "-" if build.reclaimable is None else gigabytes(build.reclaimable)
    return (
        f"{gigabytes(build.size):>12}  {on_main:>7}  {free:>12}  "
        f"{branch_name(build.checkout)}  {build.checkout.path}"
    )


def reclaimable(build: BuildUsage) -> int:
    return build.reclaimable or 0


def short_of(
    free: int, builds: int, limits: tuple[int, int, int]
) -> str | None:
    reserve, lane, most = limits
    if free - reserve * GB < lane * GB:
        return f"{gigabytes(free)} free, under the {reserve} GB reserve and a {lane} GB build"
    if builds >= most:
        return f"{builds} worktrees already hold a target/, the most is {most}"
    return None


def refusal(reason: str, builds: Sequence[BuildUsage]) -> str:
    candidates = sorted(
        (build for build in builds if build.reclaimable is not None),
        key=reclaimable,
        reverse=True,
    )
    named = ", ".join(
        f"{build.checkout.path} ({gigabytes(reclaimable(build))})"
        for build in candidates
    )
    hint = f"; worktree prune frees the builds of {named}" if named else ""
    return f"worktree: no new lane: {reason}{hint}"


def age(seconds: float) -> str:
    minutes = int(seconds // MINUTE)
    if minutes < MINUTE:
        return f"{minutes}m"
    return f"{minutes // MINUTE}h{minutes % MINUTE:02d}m"


def status_row(lane: Lane, now: float, check_in: int) -> str:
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
    parts = (branch, owned, seen, *marks, lane.checkout.path)
    return "  ".join(part for part in parts if part)


def pruned_line(checkout: Checkout, size: int, *, dry_run: bool) -> str:
    verb = "would remove" if dry_run else "removed"
    return f"{verb} {checkout.path}/target ({gigabytes(size)})"
