import os
import re
import sys
import time
from contextlib import suppress
from itertools import chain, groupby, islice
from os import link, stat_result, utime, walk
from pathlib import Path
from shutil import copy2, copytree, disk_usage, rmtree
from subprocess import CalledProcessError, CompletedProcess, TimeoutExpired
from typing import Final, final
lazy from collections.abc import Iterable, Iterator

from checks.runtime import process
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, catching, collected, partitioned
lazy from std.collections import OrderedMapping, OrderedSequence
lazy from std.result import Result

from sm_tools.core.ci.steps import checks_command
from sm_tools.core.lane.land import LandingError
from sm_tools.core.lane.worktree import (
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
from sm_tools.core.repository.data import RepositoryDataError
from sm_tools.shell.application.io import (
    current_directory,
    ensure_directory,
    file_task,
    is_directory,
    is_file,
    locked_file,
    matching_files,
    resolved,
    temporary_directory,
    user_home,
)
from sm_tools.shell.application.lane.pyproject import standards_revision
from sm_tools.shell.application.process import streamed, timed
from sm_tools.shell.interfaces.git import git
from sm_tools.shell.interfaces.lane.scratch import scratch
from sm_tools.shell.interfaces.worktree_lock import build_lock, gate_available

GH: Final = "gh"
STANDARDS_URL: Final = "https://github.com/orchestra-dev/standards.git"
STANDARDS: Final = "STANDARDS"
GATE_PROJECT: Final = "checks/pyproject.toml"

INTEGER: Final = re.compile(r"\s*[+-]?\d+(?:_\d+)*\s*")


def say(text: str) -> None:
    _ = sys.stdout.write(f"{text}\n")


def complain(text: str) -> None:
    _ = sys.stderr.write(f"{text}\n")


def copy_seed_file(source: str, destination: str) -> None:
    path = Path(source)
    if rewritten_in_place(
        FrozenList.of(path.parts), suffix=path.suffix
    ) and file_task(path.is_file, follow_symlinks=False):
        _ = file_task(copy2, path, destination, follow_symlinks=False)
    else:
        file_task(link, path, destination, follow_symlinks=False)


def cargo_lockfiles(
    directory_text: str,
    names: Iterable[str],
) -> OrderedSequence[str]:
    folder = Path(directory_text)
    return FrozenList.of(
        name
        for name in names
        if name in LOCKS
        and file_task((folder / name).is_file, follow_symlinks=False)
    )


def link_debug(built: Path, *, debug: Path) -> bool:
    match catching(OSError)(copytree)(
        built,
        debug,
        symlinks=True,
        ignore=cargo_lockfiles,
        copy_function=copy_seed_file,
    ):
        case Err():
            file_task(rmtree, debug, ignore_errors=True)
            return False
        case _:
            return True


def seed_target(built: Path, *, target: Path, copy: bool) -> str:
    file_task(target.mkdir)
    debug = target / "debug"
    copied = is_directory(built) and (
        copy or not link_debug(built, debug=debug)
    )
    if copied:
        _ = file_task(
            copytree, built, debug, symlinks=True, ignore=cargo_lockfiles
        )
    for lock in matching_files(target, "**/*"):
        if lock.name in LOCKS and lock.is_symlink() and lock.is_file():
            lock.unlink()
    return "copied" if copied else "linked"


def take_build(seed: Path, *, target: Path) -> str:
    copy = bool(os.environ.get("SM_SEED_COPY"))
    return file_task(
        seed_target,
        seed / "target/debug",
        target=target,
        copy=copy,
    )


def file_stats(target: Path) -> Iterator[stat_result]:
    for folder, _, names in file_task(walk, target):
        for name in names:
            with suppress(FileNotFoundError):
                yield file_task((Path(folder) / name).lstat)


def counted[T](keys: Iterable[T]) -> OrderedMapping[T, int]:
    return FrozenOrderedDict.of_pairs(
        (key, sum(1 for _ in group)) for key, group in groupby(keys)
    )


def target_sizes(target: Path) -> tuple[int, int]:
    stats = file_task(FrozenList[stat_result].of, file_stats(target))
    single = sum(
        found.st_blocks * 512 for found in stats if found.st_nlink == 1
    )
    linked = FrozenList.of(
        ((found.st_dev, found.st_ino), found.st_blocks * 512, found.st_nlink)
        for found in stats
        if found.st_nlink != 1
    )
    seen = counted(sorted(key for key, _, _ in linked))
    first = FrozenOrderedDict.of_pairs(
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


def uncommitted(path: Path) -> Iterator[str]:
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
    return (line[3:] for line in status.stdout.splitlines() if line[3:])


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


def modified_times(
    path: Path,
    *,
    changed: OrderedSequence[str],
) -> Iterator[float]:
    for name in changed:
        found = catching(OSError)((path / name).lstat)()
        match found:
            case Ok():
                yield found.value.st_mtime
            case _:
                pass


def last_activity(
    path: Path,
    *,
    changed: OrderedSequence[str],
) -> float | None:
    committed = git(str(path), "log", "-1", "--format=%ct").stdout.strip()
    times = modified_times(path, changed=changed)
    latest = file_task(max, times, default=None) if changed else None
    if committed.isdigit():
        when = float(committed)
        return max(when, latest) if latest is not None else when
    return latest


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
    return FrozenOrderedSet.of(logged.stdout.splitlines())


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
        commits = catching(LandingError)(identity)
        match commits(repo, revisions=f"{base}..{checkout.branch}"):
            case Ok(mine) if mine:
                main = commits(repo, revisions=f"{base}..origin/main")
                return isinstance(main, Ok) and mine <= main.value
            case _:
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


@catching(OSError)
def read_issues(path: Path) -> FrozenList[int]:
    place = issues_path(path)
    text = file_task(place.read_text, "utf-8")
    return FrozenList.of(recorded(text))


def lane_issues(path: Path) -> FrozenList[int]:
    issues = read_issues(path)
    return issues.value if isinstance(issues, Ok) else FrozenList()


def lane_of(checkout: Checkout, *, repo: Path) -> Lane:
    path = Path(checkout.path)
    changed = FrozenList.of(uncommitted(path))
    return Lane(
        checkout=checkout,
        landed=landed(checkout, repo=repo),
        uncommitted=bool(changed),
        unpushed=unpushed(path, checkout=checkout),
        last=last_activity(path, changed=changed),
        issues=lane_issues(path),
    )


def worktrees(repo: Path) -> Iterator[Checkout]:
    listed = git(str(repo), "worktree", "list", "--porcelain", "-z")
    listed.check_returncode()
    return checkouts(listed.stdout)


def is_lane(checkout: Checkout, *, seed: Path) -> bool:
    path = Path(checkout.path)
    return (
        is_directory(path)
        and resolved(path) != seed
        and not file_task((path / SEEDED).exists)
    )


def matching_lanes(
    checkouts: Iterable[Checkout],
    *,
    seed: Path,
) -> Iterator[Checkout]:
    resolved_seed = resolved(seed)
    for checkout in checkouts:
        if is_lane(checkout, seed=resolved_seed):
            yield checkout


def lane_checkouts(repo: Path, *, seed: Path) -> FrozenList[Checkout]:
    listed = islice(worktrees(repo), 1, None)
    return file_task(FrozenList[Checkout].of, matching_lanes(listed, seed=seed))


def lanes(repo: Path, *, seed: Path) -> Iterator[Lane]:
    return (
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


def git_lock_blocker(path: Path) -> str | None:
    lock = git(
        str(path), "rev-parse", "--path-format=absolute", "--git-path", "locked"
    )
    lock.check_returncode()
    place = Path(lock.stdout.strip())
    if file_task(place.exists):
        return "Git has locked the worktree"
    return None


def checkout_change(path: Path, *, branch: str | None, head: str) -> str | None:
    current = git(str(path), "rev-parse", "HEAD")
    if current.returncode or current.stdout.strip() != head:
        return "its head changed"
    reference = git(str(path), "symbolic-ref", "--quiet", "HEAD")
    expected = f"refs/heads/{branch}" if branch else ""
    if (
        reference.returncode != (0 if branch else 1)
        or reference.stdout.strip() != expected
    ):
        return "its branch changed"
    return None


def prune_blocker(
    checkout: Checkout,
    *,
    repo: Path,
    on_main: bool,
) -> str | None:
    path = Path(checkout.path)
    if reason := git_lock_blocker(path):
        return reason
    if next(uncommitted(path), None) is not None:
        return "it has uncommitted changes"
    if not on_main and not origin_branch_gone(repo, branch=checkout.branch):
        return "it has not landed"
    return None


def target_of(checkout: Checkout) -> Path | None:
    target = Path(checkout.path) / "target"
    return (
        target
        if not file_task(target.is_symlink) and is_directory(target)
        else None
    )


def lane_targets(
    checkouts: Iterable[Checkout],
    *,
    seed: Path,
) -> Iterator[tuple[Checkout, Path]]:
    for checkout in matching_lanes(checkouts, seed=seed):
        if target := target_of(checkout):
            yield checkout, target


def listed_lane_targets(
    repo: Path,
    *,
    seed: Path,
) -> FrozenList[tuple[Checkout, Path]]:
    listed = islice(worktrees(repo), 1, None)
    return file_task(
        FrozenList[tuple[Checkout, Path]].of, lane_targets(listed, seed=seed)
    )


def refuse_unreadable(error: OSError) -> None:
    raise error


@catching(OSError)
def nested_checkout(path: Path, *, own: Path | None) -> Path | None:
    for folder, directories, files in file_task(
        path.walk, on_error=refuse_unreadable
    ):
        if folder == own:
            if ".git" in directories:
                directories.remove(".git")
        elif ".git" in directories or ".git" in files:
            return folder
    return None


def nested_checkout_blocker(
    path: Path,
    *,
    own: Path | None = None,
) -> str | None:
    found = file_task(nested_checkout, path, own=own)
    match found:
        case Err():
            return f"could not inspect it for Git checkouts: {found.error}"
        case _:
            pass
    if found.value is not None:
        return f"it contains a Git checkout at {found.value}"
    return None


def build_usage(checkout: Checkout, *, repo: Path, lane: bool) -> BuildUsage:
    on_main = (
        landed(checkout, repo=repo)
        if lane
        else head_on_main(checkout, repo=repo)
    )
    target = file_task(target_of, checkout)
    if target is None:
        return BuildUsage(
            checkout=checkout, landed=on_main, size=0, reclaimable=None
        )
    size, unique = target_sizes(target)
    if lane and prune_blocker(checkout, repo=repo, on_main=on_main) is None:
        with gate_available(Path(checkout.path), create=False) as available:
            if available and nested_checkout_blocker(target) is None:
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
    listed = FrozenList.of(worktrees(repo))
    known_lanes = file_task(
        FrozenOrderedSet[Checkout].of, matching_lanes(listed[1:], seed=seed)
    )
    say(
        f"{'TARGET':>12}  {'ON MAIN':>7}  {'RECLAIMABLE':>12}  BRANCH  WORKTREE"
    )
    for checkout in listed:
        build = build_usage(checkout, repo=repo, lane=checkout in known_lanes)
        say(usage_row(build))
    return 0


def limit(name: str, *, default: int) -> int:
    value = os.environ.get(name) or str(default)
    return int(value) if INTEGER.fullmatch(value) else default


def free_bytes(path: Path) -> int:
    resolved_path = resolved(path)
    place = next(
        (parent for parent in resolved_path.parents if parent.is_dir()),
        resolved_path,
    )
    return file_task(disk_usage, place).free


def inspected(
    targets: Iterable[tuple[Checkout, Path]],
    *,
    repo: Path,
) -> Iterator[BuildUsage]:
    for checkout, _ in targets:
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
    targets = listed_lane_targets(repo, seed=resources.seed)
    reason = short_of(
        file_task(free_bytes, path),
        builds=len(targets),
        limits=resources.limits,
    )
    builds = FrozenList.of(inspected(targets, repo=repo))
    return refusal(reason, builds=builds) if reason is not None else None


def prune(repo: Path, *, seed: Path, dry_run: bool) -> int:
    for checkout, target in listed_lane_targets(repo, seed=seed):
        prune_target(
            checkout, target=target, repo=repo, seed=seed, dry_run=dry_run
        )
    return 0


def prune_target(
    checkout: Checkout,
    *,
    target: Path,
    repo: Path,
    seed: Path,
    dry_run: bool,
) -> None:
    on_main = landed(checkout, repo=repo)
    if blocker := prune_blocker(checkout, repo=repo, on_main=on_main):
        say(f"kept {target}: {blocker}")
        return
    with gate_available(Path(checkout.path), create=not dry_run) as available:
        if not available:
            say(f"kept {target}: a gate holds its lock")
            return
        if file_task(next, lane_targets((checkout,), seed=seed), None) is None:
            return
        _, size = target_sizes(target)
        if reason := nested_checkout_blocker(target) or rechecked_blocker(
            checkout, repo=repo, on_main=on_main
        ):
            say(f"kept {target}: {reason}")
            return
        if not dry_run:
            file_task(rmtree, target)
        say(pruned_line(checkout, size=size, dry_run=dry_run))


def rechecked_blocker(
    checkout: Checkout,
    *,
    repo: Path,
    on_main: bool,
) -> str | None:
    return prune_blocker(
        checkout, repo=repo, on_main=on_main
    ) or checkout_change(
        Path(checkout.path), branch=checkout.branch, head=checkout.head
    )


def status(repo: Path, *, seed: Path) -> int:
    now = time.time()
    check_in = limit("SM_LANE_CHECK_IN", default=CHECK_IN)
    for lane in FrozenList.of(lanes(repo, seed=seed)):
        say(status_row(lane, now=now, check_in=check_in))
    return 0


def add(
    branch: str,
    *,
    path: Path,
    base: str,
    resources: BuildResources,
    repo: Path,
) -> int:
    found = git(
        str(repo), "rev-parse", "--path-format=absolute", "--git-common-dir"
    )
    found.check_returncode()
    common = Path(found.stdout.strip())
    with file_task((common / ADD_LOCK).open, "a+b") as lock, locked_file(lock):
        return add_and_seed(
            branch, path=path, base=base, resources=resources, repo=repo
        )


def tracked(root: Path, *arguments: str) -> Iterator[str]:
    done = git(str(root), *arguments[:1], "-z", *arguments[1:])
    done.check_returncode()
    return (name for name in done.stdout.split("\0") if name)


def apply_source_dates(
    root: Path,
    dates: Iterable[tuple[str, tuple[int, int] | None]],
) -> None:
    for name, date in dates:
        with suppress(FileNotFoundError):
            utime(root / name, date, follow_symlinks=False)


def date_sources(
    root: Path,
    names: Iterable[str],
    *,
    date: tuple[int, int] | None = None,
    changed: Iterable[str] = (),
) -> None:
    dates = chain(
        ((name, date) for name in names), ((name, None) for name in changed)
    )
    file_task(apply_source_dates, root, dates)


def date_since(root: Path, seed: str) -> str:
    changed = FrozenList.of(
        tracked(root, "diff", "--name-only", seed, "HEAD", "--")
    )
    sources = tracked(root, "ls-files")
    config = next(filter(configures_build, changed), None)
    if config is not None:
        date_sources(root, sources)
        return f"{config} changed since the seed; touched every tracked file"
    date_sources(
        root,
        sources,
        date=(SEED_SOURCE_DATE, SEED_SOURCE_DATE),
        changed=changed,
    )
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
        if is_directory(seed)
        else None
    )
    if commit is None or commit.returncode != 0 or not is_file(seed / SEEDED):
        message = cold(str(seed))
        say(message)
        return 0
    how = take_build(seed, target=path / "target")
    dated = date_since(path, commit.stdout.strip())
    short = git(str(seed), "rev-parse", "--short", "HEAD").stdout.strip()
    say(seeded(how, commit=short))
    say(dated)
    return 0


def build_seed(seed: Path) -> int:
    git(".", "fetch", "-q", "origin").check_returncode()
    if is_directory(seed):
        checkout = ("checkout", "-q", "--detach", "origin/main")
        git(str(seed), *checkout).check_returncode()
    else:
        added = ("worktree", "add", "-q", "--detach", str(seed), "origin/main")
        git(".", *added).check_returncode()
    marker = seed / SEEDED
    file_task(marker.unlink, missing_ok=True)
    place = standards(seed)
    if place is None:
        return 1
    rust = checks_command(str(place), "run", ".")
    with build_lock(seed):
        _ = streamed(*rust, cwd=seed, check=True, env=home_environment())
        _ = streamed(
            *SEED_BUILD,
            cwd=seed,
            check=True,
            env=FrozenOrderedDict.of({
                **os.environ,
                "CARGO_PROFILE_TEST_OPT_LEVEL": "3",
            }),
        )
        file_task(marker.touch)
    size = process.run("du", "-sh", str(seed / "target"))
    size.check_returncode()
    short = git(str(seed), "rev-parse", "--short", "HEAD").stdout.strip()
    say(seed_built(short, size=size.stdout))
    return 0


def fetch_standards(rev: str, *, place: Path) -> None:
    ensure_directory(place.parent)
    with temporary_directory(prefix=f"{rev}.", parent=place.parent) as building:
        for arguments in (
            ("init", "-q"),
            ("fetch", "-q", "--depth", "1", STANDARDS_URL, rev),
            ("checkout", "-q", "FETCH_HEAD"),
        ):
            if git(str(building), *arguments).returncode != 0:
                return
        _ = catching(OSError)(file_task)(building.rename, place)


def standards(top: Path) -> Path | None:
    config = top / "pyproject.toml"
    match pinned := catching(OSError, RepositoryDataError)(standards_revision)(
        config
    ):
        case Err():
            say(f"could not read the standards pin: {pinned.error}")
            return None
        case _:
            revision = pinned.value
    chosen = os.environ.get(STANDARDS)
    place = Path(chosen) if chosen else scratch() / "sm-standards" / revision
    if not chosen and not file_task(place.exists):
        fetch_standards(revision, place=place)
    if is_file(place / GATE_PROJECT):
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


def home_environment() -> OrderedMapping[str, str] | None:
    if os.environ.get("GH_TOKEN"):
        return None
    match auth := catching(OSError, TimeoutExpired)(timed)(
        GH, "auth", "token", timeout=GH_SECONDS
    ):
        case Err():
            return None
        case _:
            token = auth.value.stdout.strip()
            return (
                FrozenOrderedDict.of({**os.environ, "GH_TOKEN": token})
                if token
                else None
            )


@catching(OSError, TimeoutExpired)
def run_home(
    command: OrderedSequence[str],
    *,
    environment: OrderedMapping[str, str] | None,
    timeout: float,
) -> CompletedProcess[str]:
    return timed(
        *command,
        cwd=user_home() / "projects",
        env=environment,
        timeout=timeout,
    )


def home(
    command: OrderedSequence[str],
    *,
    environment: OrderedMapping[str, str] | None,
    timeout: float = GH_SECONDS,
) -> Result[None, str]:
    named = " ".join(command[:3])
    match completed := run_home(
        command, environment=environment, timeout=timeout
    ):
        case Err(TimeoutExpired()):
            return Err(f"{named} timed out after {timeout:g} s")
        case Err(error):
            return Err(f"{named} could not start: {error}")
        case _:
            done = completed.value
    if done.returncode:
        said = done.stderr + done.stdout
        return Err(f"{named}: {' '.join(said.split())}")
    return Ok(None)


def claim(
    number: int,
    environment: OrderedMapping[str, str] | None,
) -> Result[int, str]:
    match ran := collected(
        home(command, environment=environment)
        for command in claim_commands(number)
    ):
        case Ok():
            say(claimed(number))
            return Ok(number)
        case _:
            complain(claim_failed(number, reason=ran.error))
            return Err(ran.error)


def claim_all(issues: OrderedSequence[int]) -> bool:
    environment = home_environment()
    claims = FrozenList.of(claim(number, environment) for number in issues)
    return not partitioned(claims).errors


PRUNE_FLAGS: Final = FrozenList((), ("--dry-run",))


def seed_dir() -> Path:
    return Path(os.environ.get("SM_SEED_DIR") or scratch() / SEED_FOLDER)


def add_lane(
    branch: str,
    *,
    path: Path,
    base: str,
    issues: OrderedSequence[int],
) -> int:
    repo = current_directory()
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
        place = issues_path(path)
        _ = file_task(
            place.write_text,
            "".join(f"{number}\n" for number in issues),
            "utf-8",
        )
    _ = show_standards(path)
    return 0


def run(arguments: OrderedSequence[str]) -> int:
    match FrozenList.of(arguments):
        case ("add", branch, path, base, *flags) if (
            issues := claims_of(FrozenList.of(flags))
        ) is not None:
            return add_lane(branch, path=Path(path), base=base, issues=issues)
        case ("standards",):
            return show_standards(current_directory())
        case ("seed",):
            return build_seed(seed_dir())
        case ("prune", *flags) if FrozenList.of(flags) in PRUNE_FLAGS:
            return prune(
                current_directory(), seed=seed_dir(), dry_run=bool(flags)
            )
        case ("usage" | "status" as command,):
            report = usage if command == "usage" else status
            return report(current_directory(), seed=seed_dir())
        case _:
            complain(USAGE)
            return 2
