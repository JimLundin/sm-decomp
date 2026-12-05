import contextlib
import fcntl
import os
import shutil
import subprocess
import sys
import tempfile
import time
from collections import Counter
from pathlib import Path
lazy from collections.abc import Generator, Iterator, Sequence

from checks.git import git
from msgspec import DecodeError
from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.shell.mtimes import date_since
from sm_tools.lane.core.land import RUST_CHECKS, LandingError, audit_command
from sm_tools.lane.core.pyproject import Pyproject
from sm_tools.lane.core.worktree import (
    ADD_LOCK,
    BOARD_ID,
    BOARD_NUMBER,
    BOARD_OWNER,
    CHECK_IN,
    GATE_PID,
    GH_SECONDS,
    IN_PROGRESS,
    ISSUES_FILE,
    LANE_GB,
    LANE_MAX,
    LOCKS,
    RESERVE_GB,
    SEED_BUILD,
    SEED_FOLDER,
    SEEDED,
    STATUS_FIELD,
    USAGE,
    BuildUsage,
    Checkout,
    Lane,
    LaneClaims,
    checkouts,
    claim_failed,
    claimed,
    claims_of,
    cold,
    item_query,
    pruned_line,
    recorded,
    refusal,
    rewritten_in_place,
    seed_built,
    seeded,
    short_of,
    status_row,
    usage_row,
)
from sm_tools.lane.shell.github import blockers
from sm_tools.lane.shell.scratch import scratch
from sm_tools.shell.repository_data import RepositoryDataError, read

GH = "gh"
STANDARDS_URL = "https://github.com/JimLundin/standards"


def link_debug(seed: Path, target: Path) -> bool:
    built = seed / "target/debug"
    try:
        _ = shutil.copytree(
            built, target / "debug", symlinks=True, copy_function=os.link
        )
    except OSError:
        shutil.rmtree(target / "debug", ignore_errors=True)
        return False
    for source in built.rglob("*"):
        if (
            source.is_file()
            and not source.is_symlink()
            and rewritten_in_place(source.parts, source.suffix)
        ):
            copy = target / "debug" / source.relative_to(built)
            copy.unlink()
            _ = shutil.copy2(source, copy)
    return True


def take_build(seed: Path, target: Path) -> str:
    target.mkdir()
    how = "linked"
    if (seed / "target/debug").is_dir() and (
        os.environ.get("SM_SEED_COPY") or not link_debug(seed, target)
    ):
        _ = shutil.copytree(
            seed / "target/debug", target / "debug", symlinks=True
        )
        how = "copied"
    for lock in target.rglob("*"):
        if lock.name in LOCKS and lock.is_file():
            lock.unlink()
    return how


def file_stats(target: Path) -> Iterator[os.stat_result]:
    for folder, _, names in os.walk(target):
        for name in names:
            with contextlib.suppress(FileNotFoundError):
                yield (Path(folder) / name).lstat()


def target_sizes(target: Path) -> tuple[int, int]:
    stats = FrozenList(file_stats(target))
    single = sum(
        found.st_blocks * 512 for found in stats if found.st_nlink == 1
    )
    linked = FrozenList(
        ((found.st_dev, found.st_ino), found.st_blocks * 512, found.st_nlink)
        for found in stats
        if found.st_nlink != 1
    )
    seen = Counter(key for key, _, _ in linked)
    first = FrozenOrderedDict(
        (key, (length, total)) for key, length, total in reversed(linked)
    )
    return (
        single + sum(length for length, _ in first.values()),
        single
        + sum(
            length
            for key, (length, total) in first.items()
            if seen.get(key) == total
        ),
    )


def uncommitted(path: Path) -> FrozenList[str]:
    status = git(
        str(path),
        "--no-optional-locks",
        "status",
        "--porcelain",
        "--untracked-files=all",
    )
    if status.returncode:
        message = f"git status in {path}: {status.stderr.strip()}"
        raise LandingError(message)
    return FrozenList(
        line[3:] for line in status.stdout.splitlines() if line[3:]
    )


def unpushed(path: Path, checkout: Checkout) -> int:
    pushed = f"origin/{checkout.branch}" if checkout.branch else ""
    exists = (
        pushed
        and not git(str(path), "rev-parse", "-q", "--verify", pushed).returncode
    )
    count = git(
        str(path),
        "rev-list",
        "--count",
        f"{pushed if exists else 'origin/main'}..HEAD",
    )
    text = count.stdout.strip()
    return int(text) if not count.returncode and text.isdigit() else 0


def last_activity(path: Path, changed: Sequence[str]) -> float | None:
    committed = git(str(path), "log", "-1", "--format=%ct").stdout.strip()
    times = [float(committed)] if committed.isdigit() else []
    for name in changed:
        with contextlib.suppress(OSError):
            times.append((path / name).lstat().st_mtime)
    return max(times) if times else None


def identity(repo: Path, revisions: str) -> FrozenOrderedSet[str]:
    logged = git(
        str(repo),
        "log",
        "--date=raw",
        "--format=%an%x00%ae%x00%ad%x00%s",
        revisions,
    )
    if logged.returncode:
        message = f"git log {revisions}: {logged.stderr.strip()}"
        raise LandingError(message)
    return FrozenOrderedSet(logged.stdout.splitlines())


def landed(checkout: Checkout, repo: Path) -> bool:
    if checkout.branch:
        created = git(
            str(repo),
            "reflog",
            "show",
            "--format=%H",
            f"refs/heads/{checkout.branch}",
        ).stdout.split()
        *_, base = created or ("origin/main",)
        try:
            mine = identity(repo, f"{base}..{checkout.branch}")
            return bool(mine) and mine <= identity(repo, f"{base}..origin/main")
        except LandingError:
            return False
    return head_on_main(checkout, repo)


def head_on_main(checkout: Checkout, repo: Path) -> bool:
    ancestor = git(
        str(repo), "merge-base", "--is-ancestor", checkout.head, "origin/main"
    )
    return ancestor.returncode == 0


def issues_path(path: Path) -> Path:
    found = git(str(path), "rev-parse", "--absolute-git-dir").stdout.strip()
    return Path(found) / ISSUES_FILE


def lane_issues(path: Path) -> FrozenList[int]:
    try:
        return recorded(issues_path(path).read_text("utf-8"))
    except OSError:
        return FrozenList()


def lane_of(checkout: Checkout, repo: Path) -> Lane:
    path = Path(checkout.path)
    changed = uncommitted(path)
    return Lane(
        checkout,
        landed(checkout, repo),
        bool(changed),
        unpushed(path, checkout),
        last_activity(path, changed),
        lane_issues(path),
    )


def worktrees(repo: Path) -> FrozenList[Checkout]:
    listed = git(str(repo), "worktree", "list", "--porcelain", "-z")
    listed.check_returncode()
    return checkouts(listed.stdout)


def is_lane(checkout: Checkout, seed: Path) -> bool:
    path = Path(checkout.path)
    return (
        path.is_dir()
        and path.resolve() != seed
        and not (path / SEEDED).exists()
    )


def lane_checkouts(repo: Path, seed: Path) -> FrozenList[Checkout]:
    seed = seed.resolve()
    return FrozenList(
        checkout for checkout in worktrees(repo)[1:] if is_lane(checkout, seed)
    )


def lanes(repo: Path, seed: Path) -> FrozenList[Lane]:
    return FrozenList(
        lane_of(checkout, repo) for checkout in lane_checkouts(repo, seed)
    )


def origin_branch_gone(repo: Path, branch: str | None) -> bool:
    if branch is None:
        return False
    ref = git(
        str(repo),
        "for-each-ref",
        "--format=%(upstream:remotename) %(upstream)",
        f"refs/heads/{branch}",
    )
    ref.check_returncode()
    remote, _, upstream = ref.stdout.strip().partition(" ")
    return (
        remote == "origin"
        and bool(upstream)
        and git(
            str(repo), "show-ref", "--verify", "--quiet", upstream
        ).returncode
        == 1
    )


@contextlib.contextmanager
def gate_available(path: Path, *, create: bool) -> Generator[bool]:
    found = git(
        str(path), "rev-parse", "--path-format=absolute", "--git-path", GATE_PID
    )
    found.check_returncode()
    place = Path(found.stdout.strip())
    with contextlib.ExitStack() as stack:
        try:
            gate = stack.enter_context(place.open("a+b" if create else "rb"))
        except FileNotFoundError:
            if create:
                raise
            yield True
            return
        mode = fcntl.LOCK_EX if create else fcntl.LOCK_SH
        try:
            fcntl.flock(gate, mode | fcntl.LOCK_NB)
        except BlockingIOError:
            yield False
        else:
            yield True


def prune_blocker(
    checkout: Checkout, repo: Path, *, on_main: bool
) -> str | None:
    path = Path(checkout.path)
    if uncommitted(path):
        return "it has uncommitted changes"
    if not on_main and not origin_branch_gone(repo, checkout.branch):
        return "it has not landed"
    return None


def target_of(checkout: Checkout) -> Path | None:
    target = Path(checkout.path) / "target"
    return target if not target.is_symlink() and target.is_dir() else None


def build_usage(checkout: Checkout, repo: Path, *, lane: bool) -> BuildUsage:
    on_main = landed(checkout, repo) if lane else head_on_main(checkout, repo)
    if (target := target_of(checkout)) is None:
        return BuildUsage(checkout, on_main, 0, None)
    size, unique = target_sizes(target)
    if lane and prune_blocker(checkout, repo, on_main=on_main) is None:
        with gate_available(Path(checkout.path), create=False) as available:
            if available:
                return BuildUsage(checkout, on_main, size, unique)
    return BuildUsage(checkout, on_main, size, None)


def usage(repo: Path, seed: Path) -> int:
    seed = seed.resolve()
    print(
        f"{'TARGET':>12}  {'ON MAIN':>7}  {'RECLAIMABLE':>12}  BRANCH  WORKTREE"
    )
    for index, checkout in enumerate(worktrees(repo)):
        build = build_usage(
            checkout, repo, lane=index > 0 and is_lane(checkout, seed)
        )
        print(usage_row(build))
    return 0


def limit(name: str, default: int) -> int:
    try:
        return int(os.environ.get(name) or default)
    except ValueError:
        return default


def free_bytes(path: Path) -> int:
    place = next(parent for parent in path.resolve().parents if parent.is_dir())
    return shutil.disk_usage(place).free


def capped(path: Path, repo: Path, seed: Path) -> str | None:
    checkouts = lane_checkouts(repo, seed)
    targets = FrozenList(
        checkout for checkout in checkouts if target_of(checkout)
    )
    reason = short_of(
        free_bytes(path),
        len(targets),
        (
            limit("SM_LANE_RESERVE_GB", RESERVE_GB),
            limit("SM_LANE_BUILD_GB", LANE_GB),
            limit("SM_LANE_MAX", LANE_MAX),
        ),
    )
    if reason is None:
        return None
    available: list[BuildUsage] = []
    for checkout in targets:
        with contextlib.suppress(
            OSError, subprocess.CalledProcessError, LandingError
        ):
            available.append(build_usage(checkout, repo, lane=True))
    return refusal(reason, available)


def prune(repo: Path, seed: Path, *, dry_run: bool) -> int:
    for checkout, target in (
        (checkout, target)
        for checkout in lane_checkouts(repo, seed)
        if (target := target_of(checkout)) is not None
    ):
        prune_target(checkout, target, repo, seed, dry_run=dry_run)
    return 0


def prune_target(
    checkout: Checkout, target: Path, repo: Path, seed: Path, *, dry_run: bool
) -> None:
    on_main = landed(checkout, repo)
    if blocker := prune_blocker(checkout, repo, on_main=on_main):
        print(f"kept {target}: {blocker}")
        return
    with gate_available(Path(checkout.path), create=not dry_run) as available:
        if not available:
            print(f"kept {target}: a gate holds its lock")
        elif target_of(checkout) is not None:
            _, size = target_sizes(target)
            if dry_run or removed(
                checkout, target, repo, seed, on_main=on_main
            ):
                print(pruned_line(checkout, size, dry_run=dry_run))


def removed(
    checkout: Checkout, target: Path, repo: Path, seed: Path, *, on_main: bool
) -> bool:
    path = Path(checkout.path)
    head = git(str(path), "rev-parse", "HEAD")
    head.check_returncode()
    if head.stdout.strip() != checkout.head:
        print(f"kept {target}: its head changed")
        return False
    if blocker := prune_blocker(checkout, repo, on_main=on_main):
        print(f"kept {target}: {blocker}")
        return False
    lane = is_lane(checkout, seed.resolve())
    if lane:
        shutil.rmtree(target)
    return lane


def status(repo: Path, seed: Path) -> int:
    now = time.time()
    check_in = limit("SM_LANE_CHECK_IN", CHECK_IN)
    for lane in lanes(repo, seed):
        print(status_row(lane, now, check_in))
    return 0


def add(branch: str, path: Path, base: str, seed: Path, repo: Path) -> int:
    found = git(
        str(repo), "rev-parse", "--path-format=absolute", "--git-common-dir"
    )
    found.check_returncode()
    common = Path(found.stdout.strip())
    with (common / ADD_LOCK).open("a+b") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        return add_and_seed(branch, path, base, seed, repo)


def add_and_seed(
    branch: str, path: Path, base: str, seed: Path, repo: Path
) -> int:
    if refused := capped(path, repo, seed):
        print(refused, file=sys.stderr)
        return 3
    added = git(
        str(repo), "worktree", "add", "-q", "-b", branch, str(path), base
    )
    if added.returncode != 0:
        print(added.stderr, end="", file=sys.stderr)
        return added.returncode
    commit = (
        git(str(seed), "rev-parse", "-q", "--verify", "HEAD")
        if seed.is_dir()
        else None
    )
    if (
        commit is None
        or commit.returncode != 0
        or not (seed / SEEDED).is_file()
    ):
        print(cold(str(seed)))
        return 0
    how = take_build(seed, path / "target")
    dated = date_since(path, commit.stdout.strip())
    short = git(str(seed), "rev-parse", "--short", "HEAD").stdout.strip()
    print(seeded(how, short))
    print(dated)
    return 0


def build_seed(seed: Path) -> int:
    git(".", "fetch", "-q", "origin").check_returncode()
    if seed.is_dir():
        checkout = ("checkout", "-q", "--detach", "origin/main")
        git(str(seed), *checkout).check_returncode()
    else:
        added = ("worktree", "add", "-q", "--detach", str(seed), "origin/main")
        git(".", *added).check_returncode()
    (seed / SEEDED).unlink(missing_ok=True)
    place = standards(seed)
    if place is None:
        return 1
    rust = (str(place / "rust/check.sh"), "step", RUST_CHECKS, ".")
    _ = subprocess.run(rust, cwd=seed, check=True)
    if read(seed / "tools/pyproject.toml", Pyproject).tool.sm_tools is not None:
        audit = standards(seed, audit=True)
        if audit is None:
            return 1
        _ = subprocess.run(
            audit_command(str(audit), "origin/main"), cwd=seed, check=True
        )
    _ = subprocess.run(
        SEED_BUILD,
        cwd=seed,
        check=True,
        env=os.environ | {"CARGO_PROFILE_TEST_OPT_LEVEL": "3"},
    )
    (seed / SEEDED).touch()
    size = subprocess.run(
        ("du", "-sh", str(seed / "target")),
        capture_output=True,
        text=True,
        check=True,
    )
    short = git(str(seed), "rev-parse", "--short", "HEAD").stdout.strip()
    print(seed_built(short, size.stdout))
    return 0


def fetch_standards(rev: str, place: Path) -> None:
    place.parent.mkdir(parents=True, exist_ok=True)
    building = Path(tempfile.mkdtemp(prefix=f"{rev}.", dir=place.parent))
    for arguments in (
        ("init", "-q"),
        ("fetch", "-q", "--depth", "1", STANDARDS_URL, rev),
        ("checkout", "-q", "FETCH_HEAD"),
    ):
        if git(str(building), *arguments).returncode != 0:
            shutil.rmtree(building)
            return
    try:
        _ = building.rename(place)
    except OSError:
        shutil.rmtree(building)


def standards(top: Path, *, audit: bool = False) -> Path | None:
    variable = "STANDARDS_AUDIT" if audit else "STANDARDS"
    chosen = os.environ.get(variable)
    place = (
        Path(chosen) if chosen else pinned_standards(top, variable, audit=audit)
    )
    if place is None:
        return None
    if (place / "rust/check.sh").is_file() and (
        audit or (place / "python/check.sh").is_file()
    ):
        return place
    print(f"no standards runner at {place}. Set {variable}.")
    return None


def pinned_standards(top: Path, variable: str, *, audit: bool) -> Path | None:
    config = top / "tools/pyproject.toml"
    try:
        tool = read(config, Pyproject).tool
    except (OSError, RepositoryDataError) as error:
        print(f"could not read the standards pin: {error}. Set {variable}.")
        return None
    if audit and tool.sm_tools is None:
        return None
    rev = (
        tool.sm_tools.standards.audit
        if audit and tool.sm_tools is not None
        else tool.uv.sources.ordered.rev
    )
    place = scratch() / "sm-standards" / rev
    if not (place / "rust/check.sh").is_file():
        fetch_standards(rev, place)
    return place


def show_standards(top: Path) -> int:
    full = standards(top)
    if full is None:
        return 1
    print(f"worktree: standards (STANDARDS) are at {full}")
    if audit := standards(top, audit=True):
        print(f"worktree: audit standards (STANDARDS_AUDIT) are at {audit}")
    return 0


class ClaimError(Exception):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def gh(repo: Path, *arguments: str) -> str:
    named = " ".join(arguments[:2])
    try:
        done = subprocess.run(
            (GH, *arguments),
            cwd=repo,
            capture_output=True,
            text=True,
            timeout=GH_SECONDS,
            check=False,
        )
    except subprocess.TimeoutExpired as error:
        message = f"gh {named} timed out after {GH_SECONDS} s"
        raise ClaimError(message) from error
    except OSError as error:
        message = f"gh {named} could not start: {error}"
        raise ClaimError(message) from error
    if done.returncode:
        message = f"gh {named}: {done.stderr.strip()}"
        raise ClaimError(message)
    return done.stdout


def board_item(number: int, repo: Path) -> str:
    item = gh(
        repo,
        "project",
        "item-list",
        BOARD_NUMBER,
        "--owner",
        BOARD_OWNER,
        "--format",
        "json",
        "--limit",
        "500",
        "-q",
        item_query(number),
    ).strip()
    if not item:
        message = f"#{number} is not on the sm-decomp board"
        raise ClaimError(message)
    return item


def assign_in_progress(number: int, repo: Path) -> None:
    _ = gh(repo, "issue", "edit", str(number), "--add-assignee", "@me")
    _ = gh(
        repo,
        "project",
        "item-edit",
        "--project-id",
        BOARD_ID,
        "--id",
        board_item(number, repo),
        "--field-id",
        STATUS_FIELD,
        "--single-select-option-id",
        IN_PROGRESS,
    )


def claim(number: int, repo: Path) -> str | None:
    try:
        assign_in_progress(number, repo)
    except ClaimError as error:
        print(claim_failed(number, str(error)), file=sys.stderr)
        return None
    return claimed(number)


def claim_all(path: Path, issues: Sequence[int], repo: Path) -> None:
    if not issues:
        return
    _ = issues_path(path).write_text(
        "".join(f"{number}\n" for number in issues), "utf-8"
    )
    for number in issues:
        if line := claim(number, repo):
            print(line)


PRUNE_FLAGS = FrozenList(((), ("--dry-run",)))


def seed_dir() -> Path:
    return Path(os.environ.get("SM_SEED_DIR") or scratch() / SEED_FOLDER)


def blockers_for(repo: Path, issues: Sequence[int]) -> FrozenList[str]:
    lines: list[str] = []
    for number in issues:
        try:
            endpoint = f"repos/{{owner}}/{{repo}}/issues/{number}/dependencies/blocked_by"
            payload = gh(
                repo, "api", "--paginate", "--slurp", f"{endpoint}?per_page=100"
            )
            lines.extend(blockers(number, payload))
        except (ClaimError, DecodeError) as error:
            message = (
                f"could not check blocked-by issues for #{number}: {error}"
            )
            raise ClaimError(message) from error
    return FrozenList(lines)


def claim_refusal(
    path: Path, repo: Path, seed: Path, claims: LaneClaims
) -> int:
    if refused := capped(path, repo, seed):
        print(refused, file=sys.stderr)
        return 3
    try:
        blockers = blockers_for(repo, claims.issues)
    except ClaimError as error:
        print(f"worktree: {error}", file=sys.stderr)
        return 1
    if not blockers or claims.reason is not None:
        return 0
    for line in blockers:
        print(f"worktree: {line}", file=sys.stderr)
    return 1


def add_lane(branch: str, path: Path, base: str, claims: LaneClaims) -> int:
    repo = Path.cwd()
    seed = seed_dir()
    if claims.issues and (refused := claim_refusal(path, repo, seed, claims)):
        return refused
    if added := add(branch, path, base, seed, repo):
        return added
    if claims.reason is not None:
        issues = ", ".join(f"#{number}" for number in claims.issues)
        audit = f"{branch} used --unblocked for {issues} with reason {claims.reason!r}"
        print(f"worktree: coord-log: {audit}")
    claim_all(path, claims.issues, repo)
    _ = show_standards(path)
    return 0


def run(arguments: Sequence[str]) -> int:
    match tuple(arguments):
        case ("add", branch, path, base, *flags) if (
            claims := claims_of(flags)
        ) is not None:
            return add_lane(branch, Path(path), base, claims)
        case ("standards",):
            return show_standards(Path.cwd())
        case ("seed",):
            return build_seed(seed_dir())
        case ("prune", *flags) if tuple(flags) in PRUNE_FLAGS:
            return prune(Path.cwd(), seed_dir(), dry_run=bool(flags))
        case ("usage" | "status" as command,):
            report = usage if command == "usage" else status
            return report(Path.cwd(), seed_dir())
        case _:
            print(USAGE, file=sys.stderr)
            return 2


def main() -> int:
    return run(sys.argv[1:])
