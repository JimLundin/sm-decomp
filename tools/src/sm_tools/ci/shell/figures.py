import argparse
import sys
from argparse import ArgumentParser
from functools import partial
from pathlib import Path
from typing import final
lazy from collections.abc import Callable, Sequence

from checks.runtime.git import has_remote, repository, top
from checks.runtime.notes import redacted
from std.record import record
from std.result import Err, Ok
lazy from checks.runtime.git import Repository
lazy from std.result import Result

from sm_tools.ci.core.trend import FIGURES_REF, Figures, figures_line, noted
from sm_tools.ci.shell.trend import measured
from sm_tools.shell.git import git
from sm_tools.shell.repository_data import RepositoryDataError


@final
@record
class Unrecorded:
    step: str
    reason: str

    @property
    def message(self) -> str:
        return f"could not {self.step}: {self.reason}"


def note_of(root: Path, commit: str) -> str:
    done = git(str(root), "notes", f"--ref={FIGURES_REF}", "show", commit)
    return done.stdout if done.returncode == 0 else ""


def opened(root: Path) -> Result[Repository, Unrecorded]:
    unopened = Unrecorded(step="open the repository", reason=str(root))
    match repository(str(root)):
        case Ok(repo):
            return Ok(repo)
        case Err():
            return Err(unopened)


def fetch_figures(root: Path) -> None:
    incoming = "refs/notes/origin/checks"
    fetched = git(str(root), "fetch", "origin", f"+{FIGURES_REF}:{incoming}")
    if fetched.returncode == 0:
        _ = git(
            str(root),
            "notes",
            f"--ref={FIGURES_REF}",
            "merge",
            "-q",
            "-s",
            "cat_sort_uniq",
            incoming,
        )


def push_figures(root: Path, *, attempts: int) -> Unrecorded | None:
    pushed = git(str(root), "push", "origin", FIGURES_REF)
    if pushed.returncode == 0:
        return None
    fetch_figures(root)
    if attempts > 1:
        return push_figures(root, attempts=attempts - 1)
    return Unrecorded(
        step=f"push {FIGURES_REF}: git push failed",
        reason=redacted(pushed.stderr),
    )


def record_figures(
    repo: Repository, commit: str, *, measure: Callable[[Path], Figures]
) -> Result[str, Unrecorded]:
    root = Path(top(repo))
    origin = has_remote(repo, name="origin")
    if origin:
        fetch_figures(root)
    if noted(note_of(root, commit)) is not None:
        return Ok(f"{commit[:9]} already records its figures")
    line = figures_line(measure(root))
    appended = git(
        str(root), "notes", f"--ref={FIGURES_REF}", "append", "-m", line, commit
    )
    if appended.returncode != 0:
        step = f"append to {commit[:9]}'s note"
        return Err(Unrecorded(step=step, reason=appended.stderr))
    if origin and (failed := push_figures(root, attempts=3)) is not None:
        return Err(failed)
    return Ok(f"recorded {line} for {commit[:9]}")


def commit_of(root: Path, revision: str) -> Result[str, Unrecorded]:
    done = git(str(root), "rev-parse", "--verify", f"{revision}^{{commit}}")
    if done.returncode != 0:
        step = f"read {revision} as a commit"
        return Err(Unrecorded(step=step, reason=done.stderr))
    return Ok(done.stdout.strip())


def recorded(root: Path, revision: str) -> Result[str, Unrecorded]:
    match commit_of(root, revision):
        case Ok(commit):
            return opened(root) >> partial(
                record_figures, commit=commit, measure=measured
            )
        case Err(unrecorded):
            return Err(unrecorded)


@final
class Arguments(argparse.Namespace):
    revision: str = "HEAD"


def run(arguments: Sequence[str]) -> int:
    parsing = ArgumentParser(
        prog="figures",
        description=(
            "Append a commit's figures to its note on refs/notes/checks and push"
            " the notes, unless the note already holds a figures line."
        ),
    )
    _ = parsing.add_argument("revision", nargs="?", default="HEAD")
    parsed = parsing.parse_args(arguments, namespace=Arguments())
    try:
        found = recorded(Path.cwd(), parsed.revision)
    except (OSError, RepositoryDataError) as error:
        print(error, file=sys.stderr)
        return 1
    match found:
        case Ok(line):
            print(line, flush=True)
            return 0
        case Err(unrecorded):
            print(unrecorded.message, file=sys.stderr)
            return 1


def main() -> int:
    return run(sys.argv[1:])
