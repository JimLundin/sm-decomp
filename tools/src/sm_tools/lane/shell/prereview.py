import sys
from pathlib import Path
lazy from collections.abc import Sequence

from std.collections import FrozenList

from sm_tools.lane.core.prereview import changed_docs, doc_findings, reported
from sm_tools.shell.process import git


class GitError(Exception):
    def __init__(self, arguments: Sequence[str], stderr: str) -> None:
        super().__init__(f"git {' '.join(arguments)} failed: {stderr.strip()}")


def read(*arguments: str, cwd: Path) -> str:
    done = git(str(cwd), *arguments)
    if done.returncode != 0:
        raise GitError(arguments, done.stderr)
    return done.stdout


def findings(root: Path, base: str) -> FrozenList[str]:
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
        diff, {path: (root / path).read_text() for path in untracked}
    )
    return FrozenList(
        finding
        for path, numbers in changed.items()
        for finding in doc_findings(path, (root / path).read_text(), numbers)
    )


def run(arguments: Sequence[str], *, cwd: Path | None = None) -> int:
    base = next(iter(arguments), "origin/main")
    try:
        root = Path(
            read("rev-parse", "--show-toplevel", cwd=cwd or Path.cwd()).strip()
        )
        found = findings(root, base)
    except GitError as error:
        print(f"prereview: {error}", file=sys.stderr)
        return 2
    for line in reported(found):
        print(line)
    return 1 if found else 0


def main() -> int:
    return run(sys.argv[1:])
