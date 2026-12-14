import contextlib
import fcntl
import os
import shutil
import sys
import tempfile
import time
from collections import Counter
from functools import partial
from pathlib import Path
lazy from collections.abc import Generator, Iterator, Mapping, Sequence

from checks.runtime import process
from checks.runtime.git import git
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Err, Ok, each, partitioned
lazy from std.result import Result

from sm_tools.lane.core.land import LandingError, gated
from sm_tools.lane.core.pyproject import Pyproject
from sm_tools.lane.core.worktree import (
    ADD_LOCK,
    CHECK_IN,
    GATE_PID,
    GH_SECONDS,
    ISSUES_FILE,
    LANE_GB,
    LANE_MAX,
    LOCKS,
    RESERVE_GB,
    SEED_BUILD,
    SEED_FOLDER,
    SEED_SOURCE_DATE,
    SEEDED,
    USAGE,
    BuildUsage,
    Checkout,
    Lane,
    checkouts,
    claim_commands,
    claim_failed,
    claimed,
    claims_of,
    cold,
    configures_build,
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
from sm_tools.lane.shell.scratch import scratch
from sm_tools.shell.repository_data import RepositoryDataError, read

GH = "gh"
STANDARDS_URL = "https://github.com/JimLundin/standards"
STANDARDS = "STANDARDS"
GATE_PROJECT = "checks/pyproject.toml"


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
            OSError, process.CalledProcessError, LandingError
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


def tracked(root: Path, *arguments: str) -> FrozenList[str]:
    done = git(str(root), *arguments[:1], "-z", *arguments[1:])
    done.check_returncode()
    return FrozenList(name for name in done.stdout.split("\0") if name)


def date_sources(
    root: Path, names: Sequence[str], date: tuple[int, int] | None = None
) -> None:
    for name in names:
        with contextlib.suppress(FileNotFoundError):
            os.utime(root / name, date, follow_symlinks=False)


def date_since(root: Path, seed: str) -> str:
    changed = tracked(root, "diff", "--name-only", seed, "HEAD", "--")
    sources = tracked(root, "ls-files")
    config = next(filter(configures_build, changed), None)
    if config is not None:
        date_sources(root, sources)
        return f"{config} changed since the seed; touched every tracked file"
    date_sources(root, sources, (SEED_SOURCE_DATE, SEED_SOURCE_DATE))
    date_sources(root, changed)
    return f"touched the {len(changed)} files changed since the seed"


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
    rust, _ = gated(str(place), "origin/main")
    _ = process.streamed(*rust, cwd=str(seed), check=True)
    _ = process.streamed(
        *SEED_BUILD,
        cwd=str(seed),
        check=True,
        env=os.environ | {"CARGO_PROFILE_TEST_OPT_LEVEL": "3"},
    )
    (seed / SEEDED).touch()
    size = process.run("du", "-sh", str(seed / "target"))
    size.check_returncode()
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


def standards(top: Path) -> Path | None:
    chosen = os.environ.get(STANDARDS)
    place = Path(chosen) if chosen else pinned_standards(top)
    if place is None:
        return None
    if (place / GATE_PROJECT).is_file():
        return place
    print(f"no standards gate at {place}. Set {STANDARDS}.")
    return None


def pinned_standards(top: Path) -> Path | None:
    config = top / "tools/pyproject.toml"
    try:
        rev = read(config, Pyproject).tool.uv.sources.checks.rev
    except (OSError, RepositoryDataError) as error:
        print(f"could not read the standards pin: {error}. Set {STANDARDS}.")
        return None
    place = scratch() / "sm-standards" / rev
    if not (place / GATE_PROJECT).is_file():
        fetch_standards(rev, place)
    return place


def show_standards(top: Path) -> int:
    full = standards(top)
    if full is None:
        return 1
    print(f"worktree: standards (STANDARDS) are at {full}")
    return 0


def home_environment() -> dict[str, str] | None:
    if os.environ.get("GH_TOKEN"):
        return None
    try:
        done = process.run(GH, "auth", "token", timeout=GH_SECONDS)
    except OSError, process.TimedOutError:
        return None
    token = done.stdout.strip()
    return {**os.environ, "GH_TOKEN": token} if token else None


def home(
    command: Sequence[str], *, environment: Mapping[str, str] | None
) -> Result[None, str]:
    named = " ".join(command[:3])
    try:
        done = process.run(
            *command,
            cwd=str(Path.home() / "projects"),
            env=environment,
            timeout=GH_SECONDS,
        )
    except process.TimedOutError:
        return Err(f"{named} timed out after {GH_SECONDS} s")
    except OSError as error:
        return Err(f"{named} could not start: {error}")
    if done.returncode:
        said = done.stderr + done.stdout
        return Err(f"{named}: {' '.join(said.split())}")
    return Ok(None)


def claim(
    number: int, environment: Mapping[str, str] | None
) -> Result[int, str]:
    ran = each(partial(home, environment=environment))(claim_commands(number))
    match ran:
        case Ok():
            print(claimed(number))
            return Ok(number)
        case Err(reason):
            print(claim_failed(number, reason), file=sys.stderr)
            return Err(reason)


def claim_all(issues: Sequence[int]) -> bool:
    environment = home_environment()
    claims = FrozenList(claim(number, environment) for number in issues)
    return not partitioned(claims).errors


PRUNE_FLAGS = FrozenList(((), ("--dry-run",)))


def seed_dir() -> Path:
    return Path(os.environ.get("SM_SEED_DIR") or scratch() / SEED_FOLDER)


def add_lane(branch: str, path: Path, base: str, issues: Sequence[int]) -> int:
    repo = Path.cwd()
    seed = seed_dir()
    if issues and (refused := capped(path, repo, seed)):
        print(refused, file=sys.stderr)
        return 3
    if not claim_all(issues):
        return 1
    if added := add(branch, path, base, seed, repo):
        return added
    if issues:
        _ = issues_path(path).write_text(
            "".join(f"{number}\n" for number in issues), "utf-8"
        )
    _ = show_standards(path)
    return 0


def run(arguments: Sequence[str]) -> int:
    match tuple(arguments):
        case ("add", branch, path, base, *flags) if (
            issues := claims_of(flags)
        ) is not None:
            return add_lane(branch, Path(path), base, issues)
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
