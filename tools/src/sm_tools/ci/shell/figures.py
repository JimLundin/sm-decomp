import argparse
import os
import sys
from pathlib import Path
lazy from collections.abc import Callable, Mapping, Sequence

from checks.runtime import notes
from checks.runtime.git import repository, top
from std.result import Err
lazy from checks.runtime.git import Repository

from sm_tools.ci.core.trend import Figures, figures_line, noted
from sm_tools.ci.shell.trend import measured
from sm_tools.shell.process import git
from sm_tools.shell.repository_data import RepositoryDataError


class FiguresError(Exception):
    def __init__(self, step: str, reason: str) -> None:
        super().__init__(f"could not {step}: {reason}")


def note_of(root: Path, commit: str) -> str:
    done = git(str(root), "notes", f"--ref={notes.REF}", "show", commit)
    return done.stdout if done.returncode == 0 else ""


def opened(root: Path) -> Repository:
    found = repository(str(root))
    if isinstance(found, Err):
        step = "open the repository"
        raise FiguresError(step, str(root))
    return found.value


def record(
    repo: Repository,
    commit: str,
    measure: Callable[[Path], Figures],
    *,
    environment: Mapping[str, str] = os.environ,
) -> str:
    root = Path(top(repo))
    _ = notes.fetch(repo, environment=environment)
    if noted(note_of(root, commit)) is not None:
        return f"{commit[:9]} already records its figures"
    line = figures_line(measure(root))
    appended = git(
        str(root), "notes", f"--ref={notes.REF}", "append", "-m", line, commit
    )
    if appended.returncode != 0:
        step = f"append to {commit[:9]}'s note"
        raise FiguresError(step, appended.stderr)
    failed = notes.push(repo, environment=environment)
    if failed is not None:
        step = f"push {notes.REF}: {failed.operation} failed"
        raise FiguresError(step, failed.diagnostic)
    return f"recorded {line} for {commit[:9]}"


def commit_of(root: Path, revision: str) -> str:
    done = git(str(root), "rev-parse", "--verify", f"{revision}^{{commit}}")
    if done.returncode != 0:
        step = f"read {revision} as a commit"
        raise FiguresError(step, done.stderr)
    return done.stdout.strip()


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
    root = Path.cwd()
    try:
        commit = commit_of(root, parsed.revision)
        print(record(opened(root), commit, measured), flush=True)
    except (FiguresError, OSError, RepositoryDataError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


def main() -> int:
    return run(sys.argv[1:])
