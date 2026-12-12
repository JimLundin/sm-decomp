import sys
from pathlib import Path
from typing import final
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.lane.core.prereview import changed_docs, doc_findings, reported
from sm_tools.shell.process import git


@final
class GitError(Exception):
    def __init__(self, arguments: Sequence[str], stderr: str) -> None:
        super().__init__(f"git {' '.join(arguments)} failed: {stderr.strip()}")


def read(*arguments: str, cwd: Path) -> str:
    done = git(str(cwd), *arguments)
    if done.returncode != 0:
        raise GitError(arguments, done.stderr)
    return done.stdout


def findings(root: Path, *, base: str) -> FrozenList[str]:
    left = read("merge-base", base, "HEAD", cwd=root).strip()
    diff = read(
        "diff",
        "-U0",
        "--find-renames",
        "--no-ext-diff",
        "--no-color",
        left,
        "--",
        "*.md",
        cwd=root,
    )
    untracked = read(
        "ls-files", "-o", "--exclude-standard", "--", "*.md", cwd=root
    ).splitlines()
    changed = changed_docs(
        diff,
        untracked=FrozenOrderedDict(
            (path, (root / path).read_text()) for path in untracked
        ),
    )
    return FrozenList(
        finding
        for path, numbers in changed.items()
        for finding in doc_findings(
            (root / path).read_text(), path=path, numbers=numbers
        )
    )


def run(arguments: Sequence[str]) -> int:
    base = next(iter(arguments), "origin/main")
    try:
        root = Path(
            read("rev-parse", "--show-toplevel", cwd=Path.cwd()).strip()
        )
        found = findings(root, base=base)
    except GitError as error:
        _ = sys.stderr.write(f"prereview: {error}\n")
        return 2
    _ = sys.stdout.writelines(f"{line}\n" for line in reported(found))
    return 1 if found else 0


def main() -> int:
    return run(sys.argv[1:])
