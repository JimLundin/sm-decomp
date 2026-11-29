import os
import shutil
import subprocess
import sys
from pathlib import Path
lazy from collections.abc import Sequence

from ordered import FrozenList

from sm_tools.ci.shell.mtimes import date_since
from sm_tools.lane.core.land import on
from sm_tools.lane.core.worktree import (
    GATE,
    LANE_GB,
    LANE_MAX,
    LOCKS,
    RESERVE_GB,
    SEED_BUILD,
    SEED_FOLDER,
    SEEDED,
    USAGE,
    Built,
    Checkout,
    checkouts,
    cold,
    kept_line,
    prunable,
    pruned_line,
    refusal,
    rewritten_in_place,
    seed_built,
    seeded,
    usage_row,
)
from sm_tools.lane.shell.scratch import scratch
from sm_tools.shell.process import git, git_out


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


def live_gate(path: Path) -> int | None:
    place = git(
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "gate.pid",
        cwd=path,
    )
    try:
        pid = int(Path(place.stdout.strip()).read_text(encoding="utf-8"))
    except OSError, ValueError:
        return None
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return None
    except PermissionError:
        return pid
    return pid


def held(path: Path) -> str | None:
    if pid := live_gate(path):
        return f"its gate is running (pid {pid})"
    status = git("status", "--porcelain", "--untracked-files=all", cwd=path)
    if status.returncode or status.stdout.strip():
        return "it has uncommitted changes"
    return None


def landed(checkout: Checkout, repo: Path) -> bool:
    if checkout.branch:
        cherry = git("cherry", "origin/main", checkout.branch, cwd=repo)
        return cherry.returncode == 0 and on(cherry.stdout)
    ancestor = git(
        "merge-base", "--is-ancestor", checkout.head, "origin/main", cwd=repo
    )
    return ancestor.returncode == 0


def lanes(repo: Path, seed: Path) -> FrozenList[Built]:
    listing = git("worktree", "list", "--porcelain", cwd=repo).stdout
    found = checkouts(listing)
    skipped = FrozenList((str(seed.resolve()), *(c.path for c in found[:1])))
    return FrozenList(
        Built(
            checkout,
            (Path(checkout.path) / "target").is_dir(),
            unique_size(Path(checkout.path) / "target"),
            landed(checkout, repo),
            held(Path(checkout.path)),
        )
        for checkout in found
        if str(Path(checkout.path).resolve()) not in skipped
        and Path(checkout.path).is_dir()
    )


def limit(name: str, default: int) -> int:
    try:
        return int(os.environ.get(name) or default)
    except ValueError:
        return default


def capped(path: Path, repo: Path, seed: Path) -> str | None:
    place = path.parent if path.parent.exists() else scratch()
    return refusal(
        shutil.disk_usage(place).free,
        lanes(repo, seed),
        (
            limit("SM_LANE_RESERVE_GB", RESERVE_GB),
            limit("SM_LANE_BUILD_GB", LANE_GB),
            limit("SM_LANE_MAX", LANE_MAX),
        ),
    )


def prune(repo: Path, seed: Path, *, dry_run: bool) -> int:
    for built in lanes(repo, seed):
        if prunable(built):
            if not dry_run:
                shutil.rmtree(Path(built.checkout.path) / "target")
            print(pruned_line(built, dry_run=dry_run))
        elif line := kept_line(built):
            print(line)
    return 0


def usage(repo: Path, seed: Path) -> int:
    for built in lanes(repo, seed):
        if built.has_target:
            print(usage_row(built))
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
    _ = subprocess.run(GATE, cwd=seed, check=True)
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


def seed_dir() -> Path:
    return Path(os.environ.get("SM_SEED_DIR") or scratch() / SEED_FOLDER)


def run(arguments: Sequence[str]) -> int:
    match tuple(arguments):
        case ("add", branch, path, base):
            return add(branch, Path(path), base, seed_dir(), Path.cwd())
        case ("seed",):
            return build_seed(seed_dir())
        case ("prune",):
            return prune(Path.cwd(), seed_dir(), dry_run=False)
        case ("prune", "--dry-run"):
            return prune(Path.cwd(), seed_dir(), dry_run=True)
        case ("usage",):
            return usage(Path.cwd(), seed_dir())
        case _:
            print(USAGE, file=sys.stderr)
            return 2


def main() -> int:
    return run(sys.argv[1:])
