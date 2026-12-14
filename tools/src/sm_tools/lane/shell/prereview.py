import sys
from functools import partial
from pathlib import Path
lazy from collections.abc import Sequence

from checks.runtime.git import git
from std.collections import FrozenList
from std.result import Err, Ok
lazy from std.result import Result

from sm_tools.lane.core.prereview import (
    changed_docs,
    doc_findings,
    finding_status,
    reported,
)


def read(*arguments: str, cwd: Path) -> Result[str, str]:
    done = git(str(cwd), *arguments)
    if done.returncode != 0:
        return Err(f"git {' '.join(arguments)} failed: {done.stderr.strip()}")
    return Ok(done.stdout)


def doc_lines(untracked: str, *, root: Path, diff: str) -> FrozenList[str]:
    changed = changed_docs(
        diff,
        {path: (root / path).read_text() for path in untracked.splitlines()},
    )
    return FrozenList(
        finding
        for path, numbers in changed.items()
        for finding in doc_findings(path, (root / path).read_text(), numbers)
    )


def changed_since(left: str, *, root: Path) -> Result[FrozenList[str], str]:
    diff = read(
        "diff",
        "-U0",
        "--find-renames",
        "--no-ext-diff",
        "--no-color",
        left.strip(),
        "--",
        "*.md",
        cwd=root,
    )
    return diff >> partial(untracked_findings, root=root)


def untracked_findings(
    diff: str, *, root: Path
) -> Result[FrozenList[str], str]:
    untracked = read(
        "ls-files", "-o", "--exclude-standard", "--", "*.md", cwd=root
    )
    return untracked >> partial(doc_lines, root=root, diff=diff)


def findings(root: Path, base: str) -> Result[FrozenList[str], str]:
    left = read("merge-base", base, "HEAD", cwd=root)
    return left >> partial(changed_since, root=root)


def top(found: str) -> Path:
    return Path(found.strip())


def run(arguments: Sequence[str]) -> int:
    base = next(iter(arguments), "origin/main")
    root = read("rev-parse", "--show-toplevel", cwd=Path.cwd()) >> top
    match root >> partial(findings, base=base):
        case Err(reason):
            print(f"prereview: {reason}", file=sys.stderr)
            return 2
        case Ok(found):
            for line in reported(found):
                print(line)
            return finding_status(found)


def main() -> int:
    return run(sys.argv[1:])
