import sys
from os import utime
from pathlib import Path
from subprocess import DEVNULL, TimeoutExpired, run

from std.collections import FrozenList

from sm_tools.ci.core.mtimes import (
    FETCH_TIMEOUT,
    NO_RECORD,
    OLD,
    RECORD,
    USAGE,
    configures_build,
    names,
    reconfigured,
    recorded,
    recorded_line,
    restored,
)
from sm_tools.shell.process import git


def tracked(root: Path, *arguments: str) -> FrozenList[str]:
    done = git(str(root), *arguments[:1], "-z", *arguments[1:])
    done.check_returncode()
    return names(done.stdout)


def date_since(root: Path, *, built_from: str) -> str:
    changed = tracked(root, "diff", "--name-only", built_from, "HEAD", "--")
    config = next(filter(configures_build, changed), None)
    if config is not None:
        touch_all(root)
        return reconfigured(built_from, config=config)
    for name in tracked(root, "ls-files"):
        file = root / name
        if file.is_symlink() or file.exists():
            utime(file, (OLD, OLD), follow_symlinks=False)
    for changed_name in changed:
        if (root / changed_name).exists():
            utime(root / changed_name)
    return restored(built_from, changed=len(changed))


def touch_all(root: Path) -> None:
    for name in tracked(root, "ls-files"):
        file = root / name
        if file.is_symlink() or file.exists():
            utime(file, follow_symlinks=False)


def has_commit(root: Path, *, commit: str) -> bool:
    return (
        git(str(root), "cat-file", "-e", f"{commit}^{{commit}}").returncode == 0
    )


def fetched(root: Path, *, commit: str, timeout: float) -> bool:
    try:
        _ = run(
            ("git", "fetch", "-q", "--no-tags", "--depth=1", "origin", commit),
            cwd=root,
            stdin=DEVNULL,
            stdout=DEVNULL,
            stderr=DEVNULL,
            timeout=timeout,
            check=False,
        )
    except TimeoutExpired:
        return False
    return has_commit(root, commit=commit)


def built_from(root: Path, *, timeout: float = FETCH_TIMEOUT) -> str | None:
    record = root / RECORD
    commit = recorded(
        record.read_text(encoding="utf-8") if record.is_file() else ""
    )
    if commit is None:
        return None
    if has_commit(root, commit=commit) or fetched(
        root, commit=commit, timeout=timeout
    ):
        return commit
    return None


def restore(root: Path) -> int:
    commit = built_from(root)
    if commit is None:
        touch_all(root)
        print(NO_RECORD)
        return 0
    print(date_since(root, built_from=commit))
    return 0


def record(root: Path) -> int:
    commit = git(str(root), "rev-parse", "--verify", "HEAD").stdout.strip()
    (root / RECORD).parent.mkdir(parents=True, exist_ok=True)
    _ = (root / RECORD).write_text(commit + "\n", encoding="utf-8")
    print(recorded_line(commit))
    return 0


def main() -> int:
    match FrozenList(sys.argv[1:]):
        case ["record"]:
            return record(Path.cwd())
        case ["restore"]:
            return restore(Path.cwd())
        case _:
            print(USAGE, file=sys.stderr)
            return 2
