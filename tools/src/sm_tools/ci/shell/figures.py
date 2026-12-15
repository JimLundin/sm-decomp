import sys
from argparse import ArgumentParser
from functools import partial
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import final
lazy from collections.abc import Callable

from checks.runtime.git import has_remote, repository, top
from checks.runtime.notes import redacted
from std.record import record
from std.result import Err, Ok, catching
lazy from checks.runtime.git import Repository
lazy from std.collections import ReadableSequence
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


def note_of(root: Path, commit: str, *, notes: str) -> str:
    done = git(str(root), "notes", f"--ref={notes}", "show", commit)
    return done.stdout if done.returncode == 0 else ""


def opened(root: Path) -> Result[Repository, Unrecorded]:
    unopened = Unrecorded(step="open the repository", reason=str(root))
    match repository(str(root)):
        case Ok(repo):
            return Ok(repo)
        case _:
            return Err(unopened)


@final
@record
class FigureNotes:
    root: Path
    stage: str
    subject: str
    origin: bool


def notes_tip(root: Path, *, notes: str) -> str:
    found = git(str(root), "rev-parse", "--verify", "--quiet", notes)
    return found.stdout.strip() if found.returncode == 0 else ""


def staged_notes(notes: FigureNotes, *, local: str) -> Result[str, Unrecorded]:
    root = str(notes.root)
    if not notes.origin:
        return seed_notes(notes, local=local, expected=local)
    advertised = git(root, "ls-remote", "--refs", "origin", FIGURES_REF)
    if advertised.returncode != 0:
        return Err(
            Unrecorded(
                step=f"read origin {FIGURES_REF}",
                reason=redacted(advertised.stderr),
            )
        )
    if not advertised.stdout.strip():
        return seed_notes(notes, local=local, expected="")
    fetched = git(
        root,
        "fetch",
        "-q",
        "--no-tags",
        "origin",
        f"+{FIGURES_REF}:{notes.stage}",
    )
    if fetched.returncode != 0:
        return Err(
            Unrecorded(
                step=f"fetch origin {FIGURES_REF}",
                reason=redacted(fetched.stderr),
            )
        )
    return Ok(notes_tip(notes.root, notes=notes.stage))


def seed_notes(
    notes: FigureNotes, *, local: str, expected: str
) -> Result[str, Unrecorded]:
    arguments = (notes.stage, local) if local else ("-d", notes.stage)
    saved = git(str(notes.root), "update-ref", *arguments)
    if saved.returncode != 0:
        return Err(
            Unrecorded(step="prepare figures notes", reason=saved.stderr)
        )
    return Ok(expected)


def snapshot_of(notes: FigureNotes, *, line: str) -> Result[str, Unrecorded]:
    root = str(notes.root)
    appended = git(
        root,
        "notes",
        f"--ref={notes.stage}",
        "append",
        "-m",
        line,
        notes.subject,
    )
    if appended.returncode != 0:
        step = f"append to {notes.subject[:9]}'s note"
        return Err(Unrecorded(step=step, reason=appended.stderr))
    made = git(
        root,
        "commit-tree",
        f"{notes.stage}^{{tree}}",
        "-m",
        "Publish figures notes",
    )
    if made.returncode != 0:
        return Err(
            Unrecorded(step="create a figures snapshot", reason=made.stderr)
        )
    return Ok(made.stdout.strip())


def publish_figures(
    notes: FigureNotes, *, snapshot: str, expected: str, local: str
) -> Unrecorded | None:
    root = str(notes.root)
    if not notes.origin:
        saved = git(root, "update-ref", FIGURES_REF, snapshot, expected)
        if saved.returncode == 0:
            return None
        return Unrecorded(step=f"update {FIGURES_REF}", reason=saved.stderr)
    published = git(
        root,
        "push",
        f"--force-with-lease={FIGURES_REF}:{expected}",
        "origin",
        f"{snapshot}:{FIGURES_REF}",
    )
    if published.returncode != 0:
        return Unrecorded(
            step=f"push {FIGURES_REF}: git push failed",
            reason=redacted(published.stderr),
        )
    if not local or local == expected:
        _ = git(root, "update-ref", FIGURES_REF, snapshot, local)
    return None


def record_attempt(
    notes: FigureNotes,
    *,
    measure: Callable[[Path], Figures],
    attempts: int,
    measured_line: str | None = None,
) -> Result[str, Unrecorded]:
    local = notes_tip(notes.root, notes=FIGURES_REF)
    staged = staged_notes(notes, local=local)
    if isinstance(staged, Err):
        return Err(staged.error)
    short = notes.subject[:9]
    if noted(note_of(notes.root, notes.subject, notes=notes.stage)) is not None:
        return Ok(f"{short} already records its figures")
    line = measured_line or figures_line(measure(notes.root))
    snapshot = snapshot_of(notes, line=line)
    if isinstance(snapshot, Err):
        return Err(snapshot.error)
    failed = publish_figures(
        notes, snapshot=snapshot.value, expected=staged.value, local=local
    )
    if failed is None:
        return Ok(f"recorded {line} for {short}")
    if attempts > 1:
        return record_attempt(
            notes, measure=measure, attempts=attempts - 1, measured_line=line
        )
    return Err(failed)


def record_figures(
    repo: Repository, commit: str, *, measure: Callable[[Path], Figures]
) -> Result[str, Unrecorded]:
    root = Path(top(repo))
    with TemporaryDirectory(prefix="figures-") as reservation:
        notes = FigureNotes(
            root=root,
            stage=f"refs/notes/figures-stage/{Path(reservation).name}",
            subject=commit,
            origin=has_remote(repo, name="origin"),
        )
        try:
            return record_attempt(notes, measure=measure, attempts=3)
        finally:
            _ = git(str(root), "update-ref", "-d", notes.stage)


def commit_of(root: Path, revision: str) -> Result[str, Unrecorded]:
    done = git(str(root), "rev-parse", "--verify", f"{revision}^{{commit}}")
    if done.returncode != 0:
        step = f"read {revision} as a commit"
        return Err(Unrecorded(step=step, reason=done.stderr))
    return Ok(done.stdout.strip())


def recorded(root: Path, revision: str) -> Result[str, Unrecorded]:
    match resolved := commit_of(root, revision):
        case Ok(commit):
            return opened(root) >> partial(
                record_figures, commit=commit, measure=measured
            )
        case _:
            return Err(resolved.error)


@final
class Arguments:
    revision: str = "HEAD"


@catching(OSError, RepositoryDataError)
def record_for_cli(revision: str) -> Result[str, Unrecorded]:
    return recorded(Path.cwd(), revision)


def run(arguments: ReadableSequence[str]) -> int:
    parsing = ArgumentParser(
        prog="figures",
        description=(
            "Append a commit's figures to its note on refs/notes/checks and push"
            " the notes, unless the note already holds a figures line."
        ),
    )
    _ = parsing.add_argument("revision", nargs="?", default="HEAD")
    parsed = parsing.parse_args(arguments, namespace=Arguments())
    found = record_for_cli(parsed.revision)
    if isinstance(found, Err):
        error = found.error
        message = error.message if isinstance(error, Unrecorded) else str(error)
        _ = sys.stderr.write(f"{message}\n")
        return 1
    _ = sys.stdout.write(f"{found.value}\n")
    _ = sys.stdout.flush()
    return 0


def main() -> int:
    return run(sys.argv[1:])
