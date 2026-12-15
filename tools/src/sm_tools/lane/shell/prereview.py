import sys
from functools import partial
from pathlib import Path, PurePosixPath

from std.collections import FrozenList, FrozenOrderedDict
from std.result import Err, Ok
lazy from std.collections import OrderedSequence, ReadableSequence
lazy from std.result import Result

from sm_tools.lane.core.prereview import (
    changed_docs,
    doc_findings,
    finding_status,
    reported,
)
from sm_tools.shell.git import git


def read(*arguments: str, cwd: Path) -> Result[str, str]:
    done = git(str(cwd), *arguments)
    if done.returncode != 0:
        return Err(f"git {' '.join(arguments)} failed: {done.stderr.strip()}")
    return Ok(done.stdout)


def doc_lines(untracked: str, *, root: Path, diff: str) -> OrderedSequence[str]:
    changed = changed_docs(
        diff,
        untracked=FrozenOrderedDict(
            (path, (root / path).read_text())
            for path in map(PurePosixPath, untracked.splitlines())
        ),
    )
    return FrozenList(
        finding
        for path, numbers in changed.items()
        for finding in doc_findings(
            (root / path).read_text(), path=path, numbers=numbers
        )
    )


def changed_since(
    left: str, *, root: Path
) -> Result[OrderedSequence[str], str]:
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
) -> Result[OrderedSequence[str], str]:
    untracked = read(
        "ls-files", "-o", "--exclude-standard", "--", "*.md", cwd=root
    )
    return untracked >> partial(doc_lines, root=root, diff=diff)


def findings(root: Path, base: str) -> Result[OrderedSequence[str], str]:
    left = read("merge-base", base, "HEAD", cwd=root)
    return left >> partial(changed_since, root=root)


def top(found: str) -> Path:
    return Path(found.strip())


def run(arguments: ReadableSequence[str]) -> int:
    base = next(iter(arguments), "origin/main")
    root = read("rev-parse", "--show-toplevel", cwd=Path.cwd()) >> top
    match checked := root >> partial(findings, base=base):
        case Ok(found):
            _ = sys.stdout.writelines(f"{line}\n" for line in reported(found))
            return finding_status(found)
        case _:
            _ = sys.stderr.write(f"prereview: {checked.error}\n")
            return 2


def main() -> int:
    return run(sys.argv[1:])
