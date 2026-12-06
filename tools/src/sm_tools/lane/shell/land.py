import argparse
import shutil
import subprocess
import sys
import time
from contextlib import suppress
from dataclasses import dataclass
from pathlib import Path
lazy from collections.abc import Callable, Sequence

from checks import process
from ordered import FrozenList

from sm_tools.ci.core.trend import Figures, figures_line
from sm_tools.ci.core.volume import change
from sm_tools.ci.shell.trend import measured
from sm_tools.lane.core.land import (
    NOTES,
    NOTES_BACKOFF_SECONDS,
    NOTES_FETCHED,
    NOTES_TRIES,
    NOTES_UNION,
    PENDING,
    POLL_SECONDS,
    POLLS,
    PR_TRIES,
    RUN_FIELDS,
    SUCCESS,
    VOLUME,
    LandingError,
    RunListingError,
    WorkflowRun,
    conflict,
    failed_check,
    growth_hint,
    growth_refused,
    held,
    landed_comment,
    notes_rejected,
    on,
    proving,
    queue_summary,
    worktrees,
)
from sm_tools.lane.core.worktree import GH_SECONDS
from sm_tools.lane.shell.github import ci_run, job_timings
from sm_tools.lane.shell.scratch import scratch
from sm_tools.lane.shell.worktree import add, identity, seed_dir, standards
from sm_tools.shell.repository_data import RepositoryDataError


@dataclass(frozen=True, slots=True)
class GitHub:
    open_pr: Callable[[str], int | None]
    create_pr: Callable[[str, str, Path], None]
    pr_head: Callable[[int], str]
    ci: Callable[[str, str], WorkflowRun | None]
    comment: Callable[[int, str], None]
    jobs: Callable[[int, int], str]


def gh(*arguments: str, timeout: int = GH_SECONDS) -> str:
    try:
        done = subprocess.run(
            ("gh", *arguments),
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
    except subprocess.TimeoutExpired as error:
        message = f"gh {' '.join(arguments[:2])} timed out"
        raise LandingError(message) from error
    if done.returncode != 0:
        message = f"gh {' '.join(arguments[:2])}: {done.stderr.strip()}"
        raise LandingError(message)
    return done.stdout


class Gh:
    @staticmethod
    def open_pr(branch: str) -> int | None:
        number = gh(
            "pr",
            "list",
            "--head",
            branch,
            "--json",
            "number",
            "--jq",
            ".[0].number",
        ).strip()
        return int(number) if number else None

    @staticmethod
    def create_pr(branch: str, title: str, body_file: Path) -> None:
        try:
            _ = gh(
                "pr",
                "create",
                "--base",
                "main",
                "--head",
                branch,
                "--title",
                title,
                "--body-file",
                str(body_file),
            )
        except LandingError as error:
            print(error, flush=True)

    @staticmethod
    def pr_head(pr: int) -> str:
        return gh(
            "pr", "view", str(pr), "--json", "headRefOid", "--jq", ".headRefOid"
        ).strip()

    @staticmethod
    def ci(branch: str, head: str) -> WorkflowRun | None:
        listing = gh(
            "run",
            "list",
            "--branch",
            branch,
            "--workflow",
            "ci.yml",
            "--json",
            RUN_FIELDS,
        )
        return ci_run(listing, head)

    @staticmethod
    def jobs(run_id: int, attempt: int) -> str:
        return gh(
            "api",
            f"repos/{{owner}}/{{repo}}/actions/runs/{run_id}/attempts/{attempt}/jobs",
            "--paginate",
            "--slurp",
            timeout=POLL_SECONDS,
        )

    @staticmethod
    def comment(pr: int, body: str) -> None:
        _ = gh("pr", "comment", str(pr), "--body", body)


def git(repo: Path, *arguments: str) -> str:
    done = process.run("git", "-C", str(repo), *arguments)
    if done.returncode != 0:
        message = f"git {' '.join(arguments)}: {done.stderr.strip()}"
        raise LandingError(message)
    return done.stdout.strip()


def holds(repo: Path, *arguments: str) -> bool:
    return process.run("git", "-C", str(repo), *arguments).returncode == 0


def tip(repo: Path, ref: str) -> str | None:
    done = process.run(
        "git",
        "-C",
        str(repo),
        "rev-parse",
        "-q",
        "--verify",
        f"{ref}^{{commit}}",
    )
    return done.stdout.strip() if done.returncode == 0 else None


@dataclass(frozen=True, slots=True)
class Landing:
    repo: Path
    name: str
    lanes: FrozenList[str]
    after: str | None
    title: str | None = None
    body_file: Path | None = None

    @property
    def branch(self) -> str:
        return f"land/{self.name}"

    @property
    def body(self) -> Path | None:
        return self.body_file if self.title is not None else None

    @property
    def worktree(self) -> Path:
        return scratch() / "collab" / f"land-{self.name}"


def base(landing: Landing) -> str:
    return git(
        landing.repo,
        "rev-parse",
        f"{landing.after or 'origin/main'}^{{commit}}",
    )


def start(landing: Landing) -> None:
    worktree = landing.worktree
    if not worktree.exists():
        try:
            status = add(
                landing.branch,
                worktree,
                base(landing),
                seed_dir(),
                landing.repo,
            )
        except (OSError, subprocess.CalledProcessError) as error:
            message = f"could not add the landing worktree {worktree}: {error}"
            raise LandingError(message) from error
        if status:
            message = f"could not add the landing worktree {worktree}"
            raise LandingError(message)
    elif tip(worktree, "CHERRY_PICK_HEAD"):
        message = f"finish or abort the cherry-pick in {worktree}, then run this again"
        raise LandingError(message, 2)


def pick_one(worktree: Path, commit: str, lane: str) -> None:
    if holds(worktree, "cherry-pick", "--ff", commit):
        print(f"picked {commit[:9]} {lane}", flush=True)
        return
    files = git(worktree, "diff", "--name-only", "--diff-filter=U").split()
    if (
        not files
        and tip(worktree, "CHERRY_PICK_HEAD")
        and holds(worktree, "diff", "--cached", "--quiet")
    ):
        _ = git(worktree, "cherry-pick", "--skip")
        print(
            f"skipped {commit[:9]} {lane}: main already has its change",
            flush=True,
        )
        return
    raise conflict(commit, lane, files, worktree)


def pick(landing: Landing) -> None:
    start(landing)
    worktree = landing.worktree
    picked = identity(worktree, f"{base(landing)}..HEAD")
    for lane in landing.lanes:
        picked |= identity(worktree, f"origin/{lane}..origin/main")
        revisions = git(
            worktree,
            "rev-list",
            "--reverse",
            "--right-only",
            "--cherry-pick",
            f"HEAD...origin/{lane}",
        )
        for commit in revisions.split():
            if identity(worktree, f"{commit}^!") <= picked:
                continue
            pick_one(worktree, commit, lane)


def prove(landing: Landing, commands: Sequence[Sequence[str]]) -> str:
    for command in commands:
        done = subprocess.run(command, cwd=landing.worktree, check=False)
        if done.returncode != 0:
            raise LandingError(failed_check(command, done.returncode))
    return git(landing.worktree, "rev-parse", "HEAD")


def engine_volume(worktree: Path, landing_base: str) -> str:
    done = subprocess.run(
        (*VOLUME, landing_base),
        cwd=worktree,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        message = f"{' '.join(VOLUME)} failed with status {done.returncode}: {done.stderr.strip()}"
        raise LandingError(message)
    return done.stdout


def body_text(body_file: Path) -> str:
    try:
        return body_file.read_text(encoding="utf-8")
    except OSError as error:
        message = f"could not read the body {body_file}: {error}"
        raise LandingError(message) from error


def measure(landing: Landing, volume: Callable[[Path, str], str]) -> None:
    landing_base = base(landing)
    measured = volume(landing.worktree, landing_base)
    print(measured, end="", flush=True)
    grown = change(measured)
    match landing.body:
        case None:
            if hint := growth_hint(grown):
                print(hint, flush=True)
        case body_file:
            if refused := growth_refused(
                grown, body_text(body_file), landing_base
            ):
                raise refused


def open_pr(
    github: GitHub, landing: Landing, body_file: Path, wait: Callable[[], None]
) -> int:
    for _ in range(PR_TRIES):
        pr = github.open_pr(landing.branch)
        if pr is not None:
            return pr
        github.create_pr(landing.branch, landing.title or "", body_file)
        wait()
    message = f"no PR for {landing.branch} after {PR_TRIES} tries"
    raise LandingError(message)


def ci_now(
    landing: Landing, github: GitHub, pr: int, head: str
) -> WorkflowRun | None:
    _ = git(landing.repo, "fetch", "-q", "origin")
    if landing.after and not holds(
        landing.repo,
        "merge-base",
        "--is-ancestor",
        landing.after,
        "origin/main",
    ):
        print(f"#{pr} waits for {landing.after[:9]} to land", flush=True)
        return None
    if github.pr_head(pr) != head:
        print(f"#{pr} waits for GitHub to show {head[:9]}", flush=True)
        return None
    run = github.ci(landing.branch, head)
    state = run.conclusion if run and run.status == "completed" else PENDING
    print(f"#{pr} {head[:9]} ci={state}", flush=True)
    return run


def report_run(github: GitHub, pr: int, run: WorkflowRun) -> None:
    label = f"#{pr} run {run.id}" if run.id is not None else f"#{pr}"
    timings = FrozenList()
    if run.id is not None and run.attempt is not None:
        with suppress(LandingError):
            timings = job_timings(github.jobs(run.id, run.attempt))
    print(f"{label}: {queue_summary(timings)}", flush=True)


def polled_ci(
    landing: Landing, github: GitHub, pr: int, head: str
) -> WorkflowRun | None:
    try:
        return ci_now(landing, github, pr, head)
    except RunListingError:
        raise
    except LandingError as error:
        print(f"#{pr} is not ready: {error}", flush=True)
        return None


def finished(run: WorkflowRun, head: str) -> None:
    if run.conclusion != SUCCESS:
        message = (
            f"the CI run on {head[:9]} ended {run.conclusion}; read its log"
        )
        raise LandingError(message, 4)


def wait_for_ci(
    landing: Landing,
    github: GitHub,
    pr: int,
    head: str,
    wait: Callable[[], None],
) -> None:
    for _ in range(POLLS):
        run = polled_ci(landing, github, pr, head)
        if run and run.status == "completed" and run.conclusion != PENDING:
            report_run(github, pr, run)
            finished(run, head)
            return
        wait()
    message = f"#{pr} timed out"
    raise LandingError(message, 5)


def remove_worktree(repo: Path, path: Path) -> None:
    shutil.rmtree(path / "target", ignore_errors=True)
    _ = git(repo, "worktree", "remove", "--force", str(path))
    _ = git(repo, "worktree", "prune")


def clean_local(
    repo: Path, branch: str, path: Path | None, target: str, *, dry_run: bool
) -> bool:
    local = tip(repo, f"refs/heads/{branch}")
    if local and on(git(repo, "cherry", target, local)):
        return remove_local(repo, branch, path, local, dry_run=dry_run)
    if local:
        print(f"kept {branch}: {local[:9]} is not on main", flush=True)
    return True


def remove_local(
    repo: Path, branch: str, path: Path | None, local: str, *, dry_run: bool
) -> bool:
    verb = "would remove" if dry_run else "removed"
    reason = (
        held(
            git(
                path,
                "status",
                "--porcelain",
                "--ignored=matching",
                "--untracked-files=all",
            )
        )
        if path
        else None
    )
    if reason:
        print(f"kept {path}: {reason}", flush=True)
        return False
    if path:
        if not dry_run:
            remove_worktree(repo, path)
        print(f"{verb} worktree {path}", flush=True)
    if not dry_run:
        _ = git(repo, "update-ref", "-d", f"refs/heads/{branch}", local)
    print(f"{verb} {branch} at {local[:9]}", flush=True)
    return True


def clean_remote(
    repo: Path, branch: str, target: str, *, dry_run: bool
) -> None:
    verb = "would remove" if dry_run else "removed"
    remote = tip(repo, f"refs/remotes/origin/{branch}")
    if not remote:
        return
    if not on(git(repo, "cherry", target, remote)):
        print(f"kept origin/{branch}: {remote[:9]} is not on main", flush=True)
        return
    if not dry_run:
        _ = git(
            repo,
            "push",
            "-q",
            f"--force-with-lease=refs/heads/{branch}:{remote}",
            "origin",
            "--delete",
            branch,
        )
    print(f"{verb} origin/{branch} at {remote[:9]}", flush=True)


def clean(landing: Landing, target: str, *, dry_run: bool) -> None:
    repo = landing.repo
    checkouts = worktrees(git(repo, "worktree", "list", "--porcelain"))
    for branch in (*landing.lanes, landing.branch):
        path = checkouts.get(branch)
        if clean_local(
            repo, branch, Path(path) if path else None, target, dry_run=dry_run
        ):
            clean_remote(repo, branch, target, dry_run=dry_run)


def push_notes(
    worktree: Path, pause: Callable[[float], None] = time.sleep
) -> None:
    reason = ""
    for attempt in range(NOTES_TRIES):
        if attempt:
            pause(NOTES_BACKOFF_SECONDS * attempt)
            _ = git(
                worktree, "fetch", "-q", "origin", f"+{NOTES}:{NOTES_FETCHED}"
            )
            merged = ("merge", "-q", "-s", NOTES_UNION, NOTES_FETCHED)
            _ = git(worktree, "notes", f"--ref={NOTES}", *merged)
        done = process.run(
            "git", "-C", str(worktree), "push", "-q", "origin", NOTES
        )
        if done.returncode == 0:
            return
        reason = done.stderr.strip()
    raise notes_rejected(NOTES_TRIES, reason)


def merge(
    landing: Landing,
    github: GitHub,
    head: str,
    body_file: Path,
    wait: Callable[[], None],
) -> None:
    push_notes(landing.worktree)
    _ = git(landing.worktree, "push", "-q", "-u", "origin", landing.branch)
    pr = open_pr(github, landing, body_file, wait)
    print(f"#{pr} opened for {landing.branch}", flush=True)
    wait_for_ci(landing, github, pr, head, wait)
    if not holds(
        landing.repo, "merge-base", "--is-ancestor", "origin/main", head
    ):
        message = "main moved; land again under a new name on the new main"
        raise LandingError(message, 3)
    _ = git(landing.repo, "push", "-q", "origin", f"{head}:refs/heads/main")
    print(f"landed #{pr} at {head[:9]}", flush=True)
    try:
        github.comment(pr, landed_comment(head))
    except LandingError as error:
        print(f"could not comment on #{pr}: {error}", flush=True)


def landed_figures(worktree: Path) -> Figures:
    try:
        return measured(worktree)
    except (OSError, RepositoryDataError) as error:
        message = f"could not measure the landing's figures: {error}"
        raise LandingError(message) from error


def record_figures(worktree: Path, head: str, figures: Figures) -> None:
    line = figures_line(figures)
    _ = git(worktree, "notes", f"--ref={NOTES}", "append", "-m", line, head)
    print(f"recorded {line} for {head[:9]}", flush=True)


@dataclass(frozen=True, slots=True)
class Measures:
    volume: Callable[[Path, str], str]
    figures: Callable[[Path], Figures]


def land(
    landing: Landing,
    github: GitHub,
    checks: Callable[[Path, str], Sequence[Sequence[str]]],
    wait: Callable[[], None],
    measures: Measures,
) -> None:
    _ = git(landing.repo, "fetch", "-q", "origin")
    pushed = tip(landing.repo, f"refs/remotes/origin/{landing.branch}")
    if pushed and holds(
        landing.repo, "merge-base", "--is-ancestor", pushed, "origin/main"
    ):
        print(f"{landing.branch} at {pushed[:9]} is on main", flush=True)
        clean(landing, "origin/main", dry_run=landing.title is None)
        return
    pick(landing)
    measure(landing, measures.volume)
    head = prove(landing, checks(landing.worktree, base(landing)))
    print(f"CHECKED {head[:9]} {landing.branch}", flush=True)
    match landing.body:
        case None:
            planned = f"push {NOTES} and {landing.branch} at {head[:9]}"
            print(
                f"dry run: would {planned}, open its PR and land it", flush=True
            )
            clean(landing, head, dry_run=True)
        case body_file:
            record_figures(
                landing.worktree, head, measures.figures(landing.worktree)
            )
            merge(landing, github, head, body_file, wait)
            clean(landing, head, dry_run=False)


def checks_in(worktree: Path, landing_base: str) -> FrozenList[FrozenList[str]]:
    match standards(worktree), standards(worktree, audit=True):
        case Path() as full, Path() as audit:
            return proving(str(full), str(audit), landing_base)
        case _:
            message = "no standards checkout to run the checks with"
            raise LandingError(message)


def parser() -> argparse.ArgumentParser:
    parsing = argparse.ArgumentParser(
        prog="land", description="Land reviewed lanes on main."
    )
    _ = parsing.add_argument("name", help="the landing branch is land/NAME")
    _ = parsing.add_argument(
        "lanes",
        nargs="+",
        metavar="lane",
        help="a reviewed branch on origin, in landing order",
    )
    _ = parsing.add_argument(
        "--after",
        help="build on this landing head and land only once it is on main",
    )
    _ = parsing.add_argument("--title")
    _ = parsing.add_argument("--body-file", type=Path)
    _ = parsing.add_argument(
        "--dry-run",
        action="store_true",
        help="pick and check; push, open and land nothing",
    )
    return parsing


def wait_a_poll() -> None:
    time.sleep(POLL_SECONDS)


class Arguments(argparse.Namespace):
    name: str = ""
    lanes: Sequence[str] = ()
    after: str | None = None
    title: str | None = None
    body_file: Path | None = None
    dry_run: bool = False


def run(arguments: Sequence[str]) -> int:
    parsing = parser()
    parsed = parsing.parse_args(arguments, namespace=Arguments())
    if not parsed.dry_run and not (parsed.title and parsed.body_file):
        parsing.error("--title and --body-file are required unless --dry-run")
    repo = Path(
        git(
            Path.cwd(),
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
        )
    ).parent
    title = None if parsed.dry_run else parsed.title
    landing = Landing(
        repo,
        parsed.name,
        FrozenList(parsed.lanes),
        parsed.after,
        title,
        parsed.body_file,
    )
    github = GitHub(
        Gh.open_pr, Gh.create_pr, Gh.pr_head, Gh.ci, Gh.comment, Gh.jobs
    )
    try:
        land(
            landing,
            github,
            checks_in,
            wait_a_poll,
            Measures(engine_volume, landed_figures),
        )
    except LandingError as error:
        print(error, file=sys.stderr)
        return error.code
    return 0


def main() -> int:
    return run(sys.argv[1:])
