import contextlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
lazy from collections.abc import Sequence

from ordered import FrozenList, FrozenOrderedSet

from sm_tools.ci.shell.mtimes import date_since
from sm_tools.lane.core.land import RUST_CHECKS, LandingError
from sm_tools.lane.core.worktree import (
    BOARD_ID,
    BOARD_NUMBER,
    BOARD_OWNER,
    CHECK_IN,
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
    Checkout,
    Lane,
    checkouts,
    claim_failed,
    claimed,
    cold,
    issues_of,
    item_query,
    kept_line,
    prunable,
    pruned_line,
    recorded,
    refusal,
    rewritten_in_place,
    seed_built,
    seeded,
    short_of,
    status_row,
)
from sm_tools.lane.shell.scratch import scratch
from sm_tools.shell.process import git, git_out

GH = "gh"
STANDARDS_URL = "https://github.com/JimLundin/standards"
PINNED = re.compile(r'^ordered = \{.*\brev = "([0-9a-f]+)"', re.MULTILINE)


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


def unique_size(target: Path) -> int:
    total = 0
    for folder, _, names in os.walk(target):
        for name in names:
            try:
                found = (Path(folder) / name).lstat()
            except OSError:
                continue
            if found.st_nlink == 1:
                total += found.st_size
    return total


def uncommitted(path: Path) -> FrozenList[str]:
    status = git("status", "--porcelain", "--untracked-files=all", cwd=path)
    return FrozenList(
        line[3:] for line in status.stdout.splitlines() if line[3:]
    )


def unpushed(path: Path, checkout: Checkout) -> int:
    pushed = f"origin/{checkout.branch}" if checkout.branch else ""
    exists = (
        pushed
        and not git("rev-parse", "-q", "--verify", pushed, cwd=path).returncode
    )
    count = git(
        "rev-list",
        "--count",
        f"{pushed if exists else 'origin/main'}..HEAD",
        cwd=path,
    )
    text = count.stdout.strip()
    return int(text) if not count.returncode and text.isdigit() else 0


def last_activity(path: Path, changed: Sequence[str]) -> float | None:
    committed = git("log", "-1", "--format=%ct", cwd=path).stdout.strip()
    times = [float(committed)] if committed.isdigit() else []
    for name in changed:
        with contextlib.suppress(OSError):
            times.append((path / name).lstat().st_mtime)
    return max(times) if times else None


def identity(repo: Path, revisions: str) -> FrozenOrderedSet[str]:
    logged = git(
        "log",
        "--date=raw",
        "--format=%an%x00%ae%x00%ad%x00%s",
        revisions,
        cwd=repo,
    )
    if logged.returncode:
        message = f"git log {revisions}: {logged.stderr.strip()}"
        raise LandingError(message)
    return FrozenOrderedSet(logged.stdout.splitlines())


def landed(checkout: Checkout, repo: Path) -> bool:
    if checkout.branch:
        created = git(
            "reflog",
            "show",
            "--format=%H",
            f"refs/heads/{checkout.branch}",
            cwd=repo,
        ).stdout.split()
        base = created[-1] if created else "origin/main"
        try:
            mine = identity(repo, f"{base}..{checkout.branch}")
            return bool(mine) and mine <= identity(repo, f"{base}..origin/main")
        except LandingError:
            return False
    ancestor = git(
        "merge-base", "--is-ancestor", checkout.head, "origin/main", cwd=repo
    )
    return ancestor.returncode == 0


def issues_path(path: Path) -> Path:
    found = git("rev-parse", "--absolute-git-dir", cwd=path).stdout.strip()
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
        (path / "target").is_dir(),
        landed(checkout, repo),
        bool(changed),
        unpushed(path, checkout),
        last_activity(path, changed),
        lane_issues(path),
    )


def lane_checkouts(repo: Path, seed: Path) -> FrozenList[Checkout]:
    listing = git("worktree", "list", "--porcelain", cwd=repo).stdout
    found = checkouts(listing)
    skipped = FrozenList((str(seed.resolve()), *(c.path for c in found[:1])))
    return FrozenList(
        checkout
        for checkout in found
        if str(Path(checkout.path).resolve()) not in skipped
        and Path(checkout.path).is_dir()
        and not (Path(checkout.path) / SEEDED).exists()
    )


def lanes(repo: Path, seed: Path) -> FrozenList[Lane]:
    return FrozenList(
        lane_of(checkout, repo) for checkout in lane_checkouts(repo, seed)
    )


def limit(name: str, default: int) -> int:
    try:
        return int(os.environ.get(name) or default)
    except ValueError:
        return default


def capped(path: Path, repo: Path, seed: Path) -> str | None:
    place = path.parent if path.parent.exists() else scratch()
    builds = sum(
        1
        for checkout in lane_checkouts(repo, seed)
        if (Path(checkout.path) / "target").is_dir()
    )
    reason = short_of(
        shutil.disk_usage(place).free,
        builds,
        (
            limit("SM_LANE_RESERVE_GB", RESERVE_GB),
            limit("SM_LANE_BUILD_GB", LANE_GB),
            limit("SM_LANE_MAX", LANE_MAX),
        ),
    )
    return refusal(reason, lanes(repo, seed)) if reason else None


def prune(repo: Path, seed: Path, *, dry_run: bool) -> int:
    for lane in lanes(repo, seed):
        if prunable(lane):
            target = Path(lane.checkout.path) / "target"
            size = unique_size(target)
            if not dry_run:
                shutil.rmtree(target)
            print(pruned_line(lane, size, dry_run=dry_run))
        elif line := kept_line(lane):
            print(line)
    return 0


def status(repo: Path, seed: Path) -> int:
    now = time.time()
    check_in = limit("SM_LANE_CHECK_IN", CHECK_IN)
    for lane in lanes(repo, seed):
        print(status_row(lane, now, check_in))
    return 0


def add(branch: str, path: Path, base: str, seed: Path, repo: Path) -> int:
    if refused := capped(path, repo, seed):
        print(refused, file=sys.stderr)
        return 3
    added = git(
        "worktree", "add", "-q", "-b", branch, str(path), base, cwd=repo
    )
    if added.returncode != 0:
        print(added.stderr, end="", file=sys.stderr)
        return added.returncode
    commit = (
        git("rev-parse", "-q", "--verify", "HEAD", cwd=seed)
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
    short = git("rev-parse", "--short", "HEAD", cwd=seed).stdout.strip()
    print(seeded(how, short))
    print(dated)
    return 0


def build_seed(seed: Path) -> int:
    _ = git_out("fetch", "-q", "origin")
    if seed.is_dir():
        _ = git_out("checkout", "-q", "--detach", "origin/main", cwd=seed)
    else:
        _ = git_out(
            "worktree", "add", "-q", "--detach", str(seed), "origin/main"
        )
    (seed / SEEDED).unlink(missing_ok=True)
    place = standards(seed)
    if place is None:
        return 1
    rust = (str(place / "rust/check.sh"), "step", RUST_CHECKS, ".")
    _ = subprocess.run(rust, cwd=seed, check=True)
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
    short = git("rev-parse", "--short", "HEAD", cwd=seed).stdout.strip()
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
        if git(*arguments, cwd=building).returncode != 0:
            shutil.rmtree(building)
            return
    try:
        _ = building.rename(place)
    except OSError:
        shutil.rmtree(building)


def standards(top: Path) -> Path | None:
    if chosen := os.environ.get("STANDARDS"):
        place = Path(chosen)
        rev = None
    else:
        pyproject = (top / "tools/pyproject.toml").read_text("utf-8")
        found = PINNED.search(pyproject)
        rev = found.group(1) if found else None
        place = scratch() / "sm-standards" / str(rev)
        if rev and not (place / "python/check.sh").is_file():
            fetch_standards(rev, place)
    if (place / "python/check.sh").is_file():
        return place
    missing = (
        f"no standards checkout at {place} for the rev {rev} that"
        " tools/pyproject.toml pins `ordered` to; set STANDARDS to one"
    )
    print(missing)
    return None


class ClaimError(Exception):
    pass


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


def add_lane(branch: str, path: Path, base: str, issues: Sequence[int]) -> int:
    repo = Path.cwd()
    if added := add(branch, path, base, seed_dir(), repo):
        return added
    claim_all(path, issues, repo)
    if place := standards(path):
        print(f"worktree: the standards for its checks are at {place}")
    return 0


def run(arguments: Sequence[str]) -> int:
    match tuple(arguments):
        case ("add", branch, path, base, *flags) if (
            issues := issues_of(flags)
        ) is not None:
            return add_lane(branch, Path(path), base, issues)
        case ("seed",):
            return build_seed(seed_dir())
        case ("prune", *flags) if tuple(flags) in PRUNE_FLAGS:
            return prune(Path.cwd(), seed_dir(), dry_run=bool(flags))
        case ("status",):
            return status(Path.cwd(), seed_dir())
        case _:
            print(USAGE, file=sys.stderr)
            return 2


def main() -> int:
    return run(sys.argv[1:])
