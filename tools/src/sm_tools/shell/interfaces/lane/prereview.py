import sys
from pathlib import Path, PurePosixPath

from std.collections import FrozenList, FrozenOrderedDict
from std.result import Err, Ok, Steps, do
lazy from std.collections import OrderedSequence
lazy from std.result import Result

from sm_tools.core.lane.prereview import (
    changed_docs,
    doc_findings,
    finding_status,
    reported,
)
from sm_tools.shell.application.io import current_directory, read_text
from sm_tools.shell.interfaces.git import git


def read(*arguments: str, cwd: Path) -> Result[str, str]:
    done = git(str(cwd), *arguments)
    if done.returncode != 0:
        return Err(f"git {' '.join(arguments)} failed: {done.stderr.strip()}")
    return Ok(done.stdout)


def doc_lines(untracked: str, *, root: Path, diff: str) -> OrderedSequence[str]:
    changed = changed_docs(
        diff,
        untracked=FrozenOrderedDict.of_pairs(
            (path, read_text(root / path))
            for path in map(PurePosixPath, untracked.splitlines())
        ),
    )
    return FrozenList.of(
        finding
        for path, numbers in changed.items()
        for finding in doc_findings(
            read_text(root / path), path=path, numbers=numbers
        )
    )


@do
def findings(root: Path, base: str) -> Steps[OrderedSequence[str], str]:
    left = yield from read("merge-base", base, "HEAD", cwd=root)
    diff = yield from read(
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
    untracked = yield from read(
        "ls-files", "-o", "--exclude-standard", "--", "*.md", cwd=root
    )
    return doc_lines(untracked, root=root, diff=diff)


@do
def review(base: str) -> Steps[OrderedSequence[str], str]:
    root = yield from read(
        "rev-parse", "--show-toplevel", cwd=current_directory()
    )
    checkout = Path(root.strip())
    issues = yield from findings(checkout, base)
    return issues


def run(arguments: OrderedSequence[str]) -> int:
    base = next(iter(arguments), "origin/main")
    match checked := review(base):
        case Ok(found):
            _ = sys.stdout.writelines(f"{line}\n" for line in reported(found))
            return finding_status(found)
        case _:
            _ = sys.stderr.write(f"prereview: {checked.error}\n")
            return 2


def main() -> int:
    return run(FrozenList.of(sys.argv[1:]))
