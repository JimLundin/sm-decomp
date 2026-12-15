import os
import re
import sys
import time
from contextlib import suppress
from fcntl import LOCK_EX, flock
from functools import partial
from itertools import groupby
from os import link, stat_result, utime, walk
from pathlib import Path
from shutil import copy2, copytree, disk_usage, rmtree
from subprocess import CalledProcessError, TimeoutExpired
from tempfile import mkdtemp
from typing import Final, final
lazy from collections.abc import (
    Iterable,
    Iterator,
    Mapping,
    Sequence,
)

from checks.runtime import process
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, each, partitioned
lazy from std.result import Result

from sm_tools.ci.core.steps import checks_command
from sm_tools.lane.core.land import LandingError
from sm_tools.lane.core.worktree import (
    ADD_LOCK,
    CHECK_IN,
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
    Limits,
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
from sm_tools.lane.shell.pyproject import standards_revision
from sm_tools.lane.shell.scratch import scratch
from sm_tools.shell.git import git
from sm_tools.shell.process import streamed, timed
from sm_tools.shell.repository_data import RepositoryDataError
from sm_tools.shell.worktree_lock import build_lock, gate_available

GH: Final = "gh"
STANDARDS_URL: Final = "https://github.com/orchestra-dev/standards.git"
STANDARDS: Final = "STANDARDS"
GATE_PROJECT: Final = "checks/pyproject.toml"

INTEGER: Final = re.compile(r"\s*[+-]?\d+(?:_\d+)*\s*")


def say(text: str) -> None:
    _ = sys.stdout.write(f"{text}\n")


def complain(text: str) -> None:
    _ = sys.stderr.write(f"{text}\n")


def link_debug(seed: Path, *, target: Path) -> bool:
    built = seed / "target/debug"
    try:
        _ = copytree(built, target / "debug", symlinks=True, copy_function=link)
    except OSError:
        rmtree(target / "debug", ignore_errors=True)
        return False
    for source in built.rglob("*"):
        if (
            not source.is_file()
            or source.is_symlink()
            or not rewritten_in_place(source.parts, suffix=source.suffix)
        ):
            continue
        copy = target / "debug" / source.relative_to(built)
        copy.unlink()
        _ = copy2(source, copy)
    return True


def take_build(seed: Path, *, target: Path) -> str:
    target.mkdir()
    copied = (seed / "target/debug").is_dir() and bool(
        os.environ.get("SM_SEED_COPY") or not link_debug(seed, target=target)
    )
    if copied:
        _ = copytree(seed / "target/debug", target / "debug", symlinks=True)
    for lock in target.rglob("*"):
        if lock.name in LOCKS and lock.is_file():
            lock.unlink()
    return "copied" if copied else "linked"


def file_stats(target: Path) -> Iterator[stat_result]:
    for folder, _, names in walk(target):
        for name in names:
            with suppress(FileNotFoundError):
                yield (Path(folder) / name).lstat()


def counted[T](keys: Iterable[T]) -> FrozenOrderedDict[T, int]:
    return FrozenOrderedDict(
        (key, sum(1 for _ in group)) for key, group in groupby(keys)
    )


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
    seen = counted(sorted(key for key, _, _ in linked))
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


def unpushed(path: Path, *, checkout: Checkout) -> int:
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


def modified(path: Path) -> float | None:
    try:
        return path.lstat().st_mtime
    except OSError:
        return None


def last_activity(path: Path, *, changed: Sequence[str]) -> float | None:
    committed = git(str(path), "log", "-1", "--format=%ct").stdout.strip()
    times = FrozenList((
        *((float(committed),) if committed.isdigit() else ()),
        *(
            found
            for found in (modified(path / name) for name in changed)
            if found is not None
        ),
    ))
    return max(times) if times else None


def identity(repo: Path, *, revisions: str) -> FrozenOrderedSet[str]:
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


def landed(checkout: Checkout, *, repo: Path) -> bool:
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
            mine = identity(repo, revisions=f"{base}..{checkout.branch}")
            return bool(mine) and mine <= identity(
                repo, revisions=f"{base}..origin/main"
            )
        except LandingError:
            return False
    return head_on_main(checkout, repo=repo)


def head_on_main(checkout: Checkout, *, repo: Path) -> bool:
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


def lane_of(checkout: Checkout, *, repo: Path) -> Lane:
    path = Path(checkout.path)
    changed = uncommitted(path)
    return Lane(
        checkout=checkout,
        landed=landed(checkout, repo=repo),
        uncommitted=bool(changed),
        unpushed=unpushed(path, checkout=checkout),
        last=last_activity(path, changed=changed),
        issues=lane_issues(path),
    )


def worktrees(repo: Path) -> FrozenList[Checkout]:
    listed = git(str(repo), "worktree", "list", "--porcelain", "-z")
    listed.check_returncode()
    return checkouts(listed.stdout)


def is_lane(checkout: Checkout, *, seed: Path) -> bool:
    path = Path(checkout.path)
    return (
        path.is_dir()
        and path.resolve() != seed
        and not (path / SEEDED).exists()
    )


def lane_checkouts(repo: Path, *, seed: Path) -> FrozenList[Checkout]:
    resolved = seed.resolve()
    return FrozenList(
        checkout
        for checkout in worktrees(repo)[1:]
        if is_lane(checkout, seed=resolved)
    )


def lanes(repo: Path, *, seed: Path) -> FrozenList[Lane]:
    return FrozenList(
        lane_of(checkout, repo=repo)
        for checkout in lane_checkouts(repo, seed=seed)
    )


def origin_branch_gone(repo: Path, *, branch: str | None) -> bool:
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


def prune_blocker(
    checkout: Checkout, *, repo: Path, on_main: bool
) -> str | None:
    path = Path(checkout.path)
    if uncommitted(path):
        return "it has uncommitted changes"
    if not on_main and not origin_branch_gone(repo, branch=checkout.branch):
        return "it has not landed"
    return None


def target_of(checkout: Checkout) -> Path | None:
    target = Path(checkout.path) / "target"
    return target if not target.is_symlink() and target.is_dir() else None


def build_usage(checkout: Checkout, *, repo: Path, lane: bool) -> BuildUsage:
    on_main = (
        landed(checkout, repo=repo)
        if lane
        else head_on_main(checkout, repo=repo)
    )
    target = target_of(checkout)
    if target is None:
        return BuildUsage(
            checkout=checkout, landed=on_main, size=0, reclaimable=None
        )
    size, unique = target_sizes(target)
    if lane and prune_blocker(checkout, repo=repo, on_main=on_main) is None:
        with gate_available(Path(checkout.path), create=False) as available:
            if available:
                return BuildUsage(
                    checkout=checkout,
                    landed=on_main,
                    size=size,
                    reclaimable=unique,
                )
    return BuildUsage(
        checkout=checkout, landed=on_main, size=size, reclaimable=None
    )


def usage(repo: Path, *, seed: Path) -> int:
    resolved = seed.resolve()
    say(
        f"{'TARGET':>12}  {'ON MAIN':>7}  {'RECLAIMABLE':>12}  BRANCH  WORKTREE"
    )
    for index, checkout in enumerate(worktrees(repo)):
        build = build_usage(
            checkout,
            repo=repo,
            lane=index > 0 and is_lane(checkout, seed=resolved),
        )
        say(usage_row(build))
    return 0


def limit(name: str, *, default: int) -> int:
    value = os.environ.get(name) or str(default)
    return int(value) if INTEGER.fullmatch(value) else default


def free_bytes(path: Path) -> int:
    place = next(parent for parent in path.resolve().parents if parent.is_dir())
    return disk_usage(place).free


def inspected(
    targets: Sequence[Checkout], *, repo: Path
) -> Iterator[BuildUsage]:
    for checkout in targets:
        with suppress(OSError, CalledProcessError, LandingError):
            yield build_usage(checkout, repo=repo, lane=True)


@final
@record
class BuildResources:
    seed: Path
    limits: Limits


def build_resources(seed: Path | None = None) -> BuildResources:
    return BuildResources(
        seed=seed or seed_dir(),
        limits=Limits(
            reserve=limit("SM_LANE_RESERVE_GB", default=RESERVE_GB),
            lane=limit("SM_LANE_BUILD_GB", default=LANE_GB),
            most=limit("SM_LANE_MAX", default=LANE_MAX),
        ),
    )


def capped(path: Path, *, repo: Path, resources: BuildResources) -> str | None:
    checkouts = lane_checkouts(repo, seed=resources.seed)
    targets = FrozenList(
        checkout for checkout in checkouts if target_of(checkout)
    )
    reason = short_of(
        free_bytes(path),
        builds=len(targets),
        limits=resources.limits,
    )
    return (
        refusal(reason, builds=FrozenList(inspected(targets, repo=repo)))
        if reason is not None
        else None
    )


def prune(repo: Path, *, seed: Path, dry_run: bool) -> int:
    for checkout, target in (
        (checkout, target)
        for checkout in lane_checkouts(repo, seed=seed)
        if (target := target_of(checkout)) is not None
    ):
        prune_target(
            checkout, target=target, repo=repo, seed=seed, dry_run=dry_run
        )
    return 0


def prune_target(
    checkout: Checkout, *, target: Path, repo: Path, seed: Path, dry_run: bool
) -> None:
    on_main = landed(checkout, repo=repo)
    if blocker := prune_blocker(checkout, repo=repo, on_main=on_main):
        say(f"kept {target}: {blocker}")
        return
    with gate_available(Path(checkout.path), create=not dry_run) as available:
        if not available:
            say(f"kept {target}: a gate holds its lock")
        elif target_of(checkout) is not None:
            _, size = target_sizes(target)
            if dry_run or removed(
                checkout, target=target, repo=repo, seed=seed, on_main=on_main
            ):
                say(pruned_line(checkout, size=size, dry_run=dry_run))


def removed(
    checkout: Checkout, *, target: Path, repo: Path, seed: Path, on_main: bool
) -> bool:
    path = Path(checkout.path)
    head = git(str(path), "rev-parse", "HEAD")
    head.check_returncode()
    if head.stdout.strip() != checkout.head:
        say(f"kept {target}: its head changed")
        return False
    if blocker := prune_blocker(checkout, repo=repo, on_main=on_main):
        say(f"kept {target}: {blocker}")
        return False
    lane = is_lane(checkout, seed=seed.resolve())
    if lane:
        rmtree(target)
    return lane


def status(repo: Path, *, seed: Path) -> int:
    now = time.time()
    check_in = limit("SM_LANE_CHECK_IN", default=CHECK_IN)
    for lane in lanes(repo, seed=seed):
        say(status_row(lane, now=now, check_in=check_in))
    return 0


def add(
    branch: str, *, path: Path, base: str, resources: BuildResources, repo: Path
) -> int:
    found = git(
        str(repo), "rev-parse", "--path-format=absolute", "--git-common-dir"
    )
    found.check_returncode()
    common = Path(found.stdout.strip())
    with (common / ADD_LOCK).open("a+b") as lock:
        flock(lock, LOCK_EX)
        return add_and_seed(
            branch, path=path, base=base, resources=resources, repo=repo
        )


def tracked(root: Path, *arguments: str) -> FrozenList[str]:
    done = git(str(root), *arguments[:1], "-z", *arguments[1:])
    done.check_returncode()
    return FrozenList(name for name in done.stdout.split("\0") if name)


def date_sources(
    root: Path, names: Sequence[str], *, date: tuple[int, int] | None = None
) -> None:
    for name in names:
        with suppress(FileNotFoundError):
            utime(root / name, date, follow_symlinks=False)


def date_since(root: Path, seed: str) -> str:
    changed = tracked(root, "diff", "--name-only", seed, "HEAD", "--")
    sources = tracked(root, "ls-files")
    config = next(filter(configures_build, changed), None)
    if config is not None:
        date_sources(root, sources)
        return f"{config} changed since the seed; touched every tracked file"
    date_sources(root, sources, date=(SEED_SOURCE_DATE, SEED_SOURCE_DATE))
    date_sources(root, changed)
    return f"touched the {len(changed)} files changed since the seed"


def add_and_seed(
    branch: str,
    *,
    path: Path,
    base: str,
    resources: BuildResources,
    repo: Path,
) -> int:
    if refused := capped(path, repo=repo, resources=resources):
        complain(refused)
        return 3
    seed = resources.seed
    added = git(
        str(repo), "worktree", "add", "-q", "-b", branch, str(path), base
    )
    if added.returncode != 0:
        _ = sys.stderr.write(added.stderr)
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
        say(cold(str(seed)))
        return 0
    how = take_build(seed, target=path / "target")
    dated = date_since(path, commit.stdout.strip())
    short = git(str(seed), "rev-parse", "--short", "HEAD").stdout.strip()
    say(seeded(how, commit=short))
    say(dated)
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
    rust = checks_command(str(place), "run", ".")
    with build_lock(seed):
        _ = streamed(*rust, cwd=str(seed), check=True, env=home_environment())
        _ = streamed(
            *SEED_BUILD,
            cwd=str(seed),
            check=True,
            env=FrozenOrderedDict.of({
                **os.environ,
                "CARGO_PROFILE_TEST_OPT_LEVEL": "3",
            }),
        )
        (seed / SEEDED).touch()
    size = process.run("du", "-sh", str(seed / "target"))
    size.check_returncode()
    short = git(str(seed), "rev-parse", "--short", "HEAD").stdout.strip()
    say(seed_built(short, size=size.stdout))
    return 0


def fetch_standards(rev: str, *, place: Path) -> None:
    place.parent.mkdir(parents=True, exist_ok=True)
    building = Path(mkdtemp(prefix=f"{rev}.", dir=place.parent))
    for arguments in (
        ("init", "-q"),
        ("fetch", "-q", "--depth", "1", STANDARDS_URL, rev),
        ("checkout", "-q", "FETCH_HEAD"),
    ):
        if git(str(building), *arguments).returncode != 0:
            rmtree(building)
            return
    try:
        _ = building.rename(place)
    except OSError:
        rmtree(building)


def standards(top: Path) -> Path | None:
    config = top / "tools/pyproject.toml"
    try:
        revision = standards_revision(config)
    except (OSError, RepositoryDataError) as error:
        say(f"could not read the standards pin: {error}")
        return None
    chosen = os.environ.get(STANDARDS)
    place = Path(chosen) if chosen else scratch() / "sm-standards" / revision
    if not chosen and not place.exists():
        fetch_standards(revision, place=place)
    if (place / GATE_PROJECT).is_file():
        head = git(str(place), "rev-parse", "HEAD")
        if head.returncode == 0 and head.stdout.strip() == revision:
            return place
    say(f"expected standards {revision} at {place}. Check {STANDARDS}.")
    return None


def show_standards(top: Path) -> int:
    full = standards(top)
    if full is None:
        return 1
    say(f"worktree: standards (STANDARDS) are at {full}")
    return 0


def home_environment() -> Mapping[str, str] | None:
    if os.environ.get("GH_TOKEN"):
        return None
    try:
        done = timed(GH, "auth", "token", timeout=GH_SECONDS)
    except OSError, TimeoutExpired:
        return None
    token = done.stdout.strip()
    return (
        FrozenOrderedDict.of({**os.environ, "GH_TOKEN": token})
        if token
        else None
    )


def home(
    command: Sequence[str],
    *,
    environment: Mapping[str, str] | None,
    timeout: float = GH_SECONDS,
) -> Result[None, str]:
    named = " ".join(command[:3])
    try:
        done = timed(
            *command,
            cwd=Path.home() / "projects",
            env=environment,
            timeout=timeout,
        )
    except TimeoutExpired:
        return Err(f"{named} timed out after {timeout:g} s")
    except OSError as error:
        return Err(f"{named} could not start: {error}")
    if done.returncode:
        said = done.stderr + done.stdout
        return Err(f"{named}: {' '.join(said.split())}")
    return Ok(None)


def claim(
    number: int, environment: Mapping[str, str] | None
) -> Result[int, str]:
    match ran := each(partial(home, environment=environment))(
        claim_commands(number)
    ):
        case Ok():
            say(claimed(number))
            return Ok(number)
        case _:
            complain(claim_failed(number, reason=ran.error))
            return Err(ran.error)


def claim_all(issues: Sequence[int]) -> bool:
    environment = home_environment()
    claims = FrozenList(claim(number, environment) for number in issues)
    return not partitioned(claims).errors


PRUNE_FLAGS: Final = FrozenList(((), ("--dry-run",)))


def seed_dir() -> Path:
    return Path(os.environ.get("SM_SEED_DIR") or scratch() / SEED_FOLDER)


def add_lane(
    branch: str, *, path: Path, base: str, issues: Sequence[int]
) -> int:
    repo = Path.cwd()
    resources = build_resources()
    if issues and (refused := capped(path, repo=repo, resources=resources)):
        complain(refused)
        return 3
    if not claim_all(issues):
        return 1
    if added := add(
        branch, path=path, base=base, resources=resources, repo=repo
    ):
        return added
    if issues:
        _ = issues_path(path).write_text(
            "".join(f"{number}\n" for number in issues), "utf-8"
        )
    _ = show_standards(path)
    return 0


def run(arguments: Sequence[str]) -> int:
    match FrozenList(arguments):
        case ("add", branch, path, base, *flags) if (
            issues := claims_of(flags)
        ) is not None:
            return add_lane(branch, path=Path(path), base=base, issues=issues)
        case ("standards",):
            return show_standards(Path.cwd())
        case ("seed",):
            return build_seed(seed_dir())
        case ("prune", *flags) if FrozenList(flags) in PRUNE_FLAGS:
            return prune(Path.cwd(), seed=seed_dir(), dry_run=bool(flags))
        case ("usage" | "status" as command,):
            report = usage if command == "usage" else status
            return report(Path.cwd(), seed=seed_dir())
        case _:
            complain(USAGE)
            return 2
