import argparse
import sys
from dataclasses import dataclass
from functools import partial
from pathlib import Path
lazy from collections.abc import Callable, Sequence

from checks.runtime import notes
from checks.runtime.git import git, repository, top
from std.result import Err, Ok, outcome
lazy from checks.runtime.git import Repository
lazy from std.result import Result

from sm_tools.ci.core.trend import Figures, figures_line, noted
from sm_tools.ci.shell.trend import measured
from sm_tools.shell.repository_data import RepositoryDataError


@dataclass(frozen=True, slots=True)
class Unrecorded:
    step: str
    reason: str

    @property
    def message(self) -> str:
        return f"could not {self.step}: {self.reason}"


def note_of(root: Path, commit: str) -> str:
    done = git(str(root), "notes", f"--ref={notes.REF}", "show", commit)
    return done.stdout if done.returncode == 0 else ""


def opened(root: Path) -> Result[Repository, Unrecorded]:
    unopened = Unrecorded("open the repository", str(root))
    return outcome(repository(str(root)), otherwise=unopened)


def record(
    repo: Repository, commit: str, measure: Callable[[Path], Figures]
) -> Result[str, Unrecorded]:
    root = Path(top(repo))
    _ = notes.fetch(repo)
    if noted(note_of(root, commit)) is not None:
        return Ok(f"{commit[:9]} already records its figures")
    line = figures_line(measure(root))
    appended = git(
        str(root), "notes", f"--ref={notes.REF}", "append", "-m", line, commit
    )
    if appended.returncode != 0:
        step = f"append to {commit[:9]}'s note"
        return Err(Unrecorded(step, appended.stderr))
    failed = notes.push(repo)
    if failed is not None:
        step = f"push {notes.REF}: {failed.operation} failed"
        return Err(Unrecorded(step, failed.diagnostic))
    return Ok(f"recorded {line} for {commit[:9]}")


def commit_of(root: Path, revision: str) -> Result[str, Unrecorded]:
    done = git(str(root), "rev-parse", "--verify", f"{revision}^{{commit}}")
    if done.returncode != 0:
        step = f"read {revision} as a commit"
        return Err(Unrecorded(step, done.stderr))
    return Ok(done.stdout.strip())


def recorded(root: Path, revision: str) -> Result[str, Unrecorded]:
    match commit_of(root, revision):
        case Ok(commit):
            return opened(root) >> partial(
                record, commit=commit, measure=measured
            )
        case Err(unrecorded):
            return Err(unrecorded)


class Arguments(argparse.Namespace):
    revision: str = "HEAD"


def run(arguments: Sequence[str]) -> int:
    parsing = argparse.ArgumentParser(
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
