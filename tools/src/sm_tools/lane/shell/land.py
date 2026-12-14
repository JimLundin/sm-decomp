import argparse
import shutil
import sys
import time
from dataclasses import dataclass
from functools import partial
from pathlib import Path
from subprocess import CalledProcessError, TimeoutExpired
lazy from collections.abc import Callable, Sequence

from checks.runtime.git import resolved
from checks.runtime.process import run as run_process
from std.collections import FrozenList
lazy from checks.runtime.process import ProcessResult

from sm_tools.ci.core.volume import change
from sm_tools.lane.core.land import (
    LIBRARIAN_OUTCOMES,
    PENDING,
    POLL_SECONDS,
    POLLS,
    PR_TRIES,
    RUN_FIELDS,
    SUCCESS,
    VOLUME,
    LandingError,
    Proof,
    RunListingError,
    WorkflowRun,
    budget,
    conflict,
    failed_check,
    held,
    landed_comment,
    named_milestone,
    on,
    over_budget,
    proving,
    standing,
    unbudgeted,
    unmeasured,
    worktrees,
)
from sm_tools.lane.core.worktree import GH_SECONDS
from sm_tools.lane.shell.github import ci_run
from sm_tools.lane.shell.scratch import scratch
from sm_tools.lane.shell.worktree import add, identity, seed_dir, standards
from sm_tools.shell import process
from sm_tools.shell.git import git


@dataclass(frozen=True, slots=True)
class GitHub:
    open_pr: Callable[[str], int | None]
    create_pr: Callable[[str, str, Path], None]
    pr_head: Callable[[int], str]
    ci: Callable[[str, str], WorkflowRun | None]
    comment: Callable[[int, str], None]
    milestone: Callable[[int], str]


def gh(*arguments: str, timeout: int = GH_SECONDS) -> str:
    try:
        done = process.timed("gh", *arguments, timeout=timeout)
    except TimeoutExpired as error:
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
    def milestone(number: int) -> str:
        return gh(
            "api",
            f"repos/{{owner}}/{{repo}}/milestones/{number}",
            "--jq",
            ".description",
        )

    @staticmethod
    def comment(pr: int, body: str) -> None:
        _ = gh("pr", "comment", str(pr), "--body", body)


def required(result: ProcessResult) -> str:
    try:
        result.check_returncode()
    except CalledProcessError as error:
        message = f"{error}: {result.stderr.strip()}"
        raise LandingError(message) from error
    return result.stdout.strip()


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
    revision = git(
        str(landing.repo),
        "rev-parse",
        f"{landing.after or 'origin/main'}^{{commit}}",
    )
    return required(revision)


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
        except (OSError, CalledProcessError) as error:
            message = f"could not add the landing worktree {worktree}: {error}"
            raise LandingError(message) from error
        if status:
            message = f"could not add the landing worktree {worktree}"
            raise LandingError(message)
    elif resolved(str(worktree), revision="CHERRY_PICK_HEAD"):
        message = f"finish or abort the cherry-pick in {worktree}, then run this again"
        raise LandingError(message, 2)


def pick_one(worktree: Path, commit: str, lane: str) -> None:
    picked = run_process(
        "git", "cherry-pick", "--ff", commit, cwd=str(worktree)
    )
    if picked.returncode == 0:
        print(f"picked {commit[:9]} {lane}", flush=True)
        return
    unmerged = git(str(worktree), "diff", "--name-only", "--diff-filter=U")
    files = required(unmerged).split()
    if (
        not files
        and resolved(str(worktree), revision="CHERRY_PICK_HEAD")
        and git(str(worktree), "diff", "--cached", "--quiet").returncode == 0
    ):
        _ = required(git(str(worktree), "cherry-pick", "--skip"))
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
            str(worktree),
            "rev-list",
            "--reverse",
            "--right-only",
            "--cherry-pick",
            f"HEAD...origin/{lane}",
        )
        for commit in required(revisions).split():
            if identity(worktree, f"{commit}^!") <= picked:
                continue
            pick_one(worktree, commit, lane)


def prove(landing: Landing, commands: Sequence[Sequence[str]]) -> str:
    for command in commands:
        status = process.streamed(*command, cwd=str(landing.worktree))
        if status != 0:
            raise LandingError(failed_check(command, status))
    return required(git(str(landing.worktree), "rev-parse", "HEAD"))


def engine_volume(worktree: Path, landing_base: str) -> str:
    done = run_process(*VOLUME, landing_base, cwd=str(worktree))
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


def engine_change(
    landing: Landing, volume: Callable[[Path, str], str], revision: str
) -> tuple[str, int]:
    measured = volume(landing.worktree, revision)
    grown = change(measured)
    if grown is None:
        print(measured, end="", flush=True)
        raise unmeasured(revision)
    return measured, grown


def hold_budget(
    landing: Landing,
    github: GitHub,
    volume: Callable[[Path, str], str],
    own: int,
) -> None:
    if landing.body_file is None:
        message = "no --body-file, so no milestone to measure against"
        raise LandingError(message)
    match named_milestone(body_text(landing.body_file)):
        case None:
            refused = unbudgeted(own)
        case number:
            plan = budget(number, github.milestone(number))
            _, running = engine_change(landing, volume, plan.start)
            print(standing(plan, running, own), flush=True)
            refused = over_budget(plan, running, own)
    if refused is not None:
        raise refused


def measure(
    landing: Landing, github: GitHub, volume: Callable[[Path, str], str]
) -> None:
    measured, own = engine_change(landing, volume, base(landing))
    print(measured, end="", flush=True)
    try:
        hold_budget(landing, github, volume, own)
    except LandingError as refused:
        if landing.body is not None:
            raise
        print(f"dry run: {refused}", flush=True)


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
    _ = required(git(str(landing.repo), "fetch", "-q", "origin"))
    if (
        landing.after
        and git(
            str(landing.repo),
            "merge-base",
            "--is-ancestor",
            landing.after,
            "origin/main",
        ).returncode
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
            finished(run, head)
            return
        wait()
    message = f"#{pr} timed out"
    raise LandingError(message, 5)


def remove_worktree(repo: Path, path: Path) -> None:
    shutil.rmtree(path / "target", ignore_errors=True)
    _ = required(git(str(repo), "worktree", "remove", "--force", str(path)))
    _ = required(git(str(repo), "worktree", "prune"))


def clean_local(
    repo: Path, branch: str, path: Path | None, target: str, *, dry_run: bool
) -> bool:
    local = resolved(str(repo), revision=f"refs/heads/{branch}")
    if local:
        cherry = git(str(repo), "cherry", target, local)
        if on(required(cherry)):
            return remove_local(repo, branch, path, local, dry_run=dry_run)
        print(f"kept {branch}: {local[:9]} is not on main", flush=True)
    return True


def remove_local(
    repo: Path, branch: str, path: Path | None, local: str, *, dry_run: bool
) -> bool:
    verb = "would remove" if dry_run else "removed"
    reason = None
    if path:
        status = git(
            str(path),
            "status",
            "--porcelain",
            "--ignored=matching",
            "--untracked-files=all",
        )
        reason = held(required(status))
    if reason:
        print(f"kept {path}: {reason}", flush=True)
        return False
    if path:
        if not dry_run:
            remove_worktree(repo, path)
        print(f"{verb} worktree {path}", flush=True)
    if not dry_run:
        _ = required(
            git(str(repo), "update-ref", "-d", f"refs/heads/{branch}", local)
        )
    print(f"{verb} {branch} at {local[:9]}", flush=True)
    return True


def clean_remote(
    repo: Path, branch: str, target: str, *, dry_run: bool
) -> None:
    verb = "would remove" if dry_run else "removed"
    remote = resolved(str(repo), revision=f"refs/remotes/origin/{branch}")
    if not remote:
        return
    cherry = git(str(repo), "cherry", target, remote)
    if not on(required(cherry)):
        print(f"kept origin/{branch}: {remote[:9]} is not on main", flush=True)
        return
    if not dry_run:
        pushed = git(
            str(repo),
            "push",
            "-q",
            f"--force-with-lease=refs/heads/{branch}:{remote}",
            "origin",
            "--delete",
            branch,
        )
        _ = required(pushed)
    print(f"{verb} origin/{branch} at {remote[:9]}", flush=True)


def clean(landing: Landing, target: str, *, dry_run: bool) -> None:
    repo = landing.repo
    listed = git(str(repo), "worktree", "list", "--porcelain")
    checkouts = worktrees(required(listed))
    for branch in (*landing.lanes, landing.branch):
        path = checkouts.get(branch)
        if clean_local(
            repo, branch, Path(path) if path else None, target, dry_run=dry_run
        ):
            clean_remote(repo, branch, target, dry_run=dry_run)


def merge(
    landing: Landing,
    github: GitHub,
    head: str,
    body_file: Path,
    wait: Callable[[], None],
) -> None:
    pushed = git(
        str(landing.worktree), "push", "-q", "-u", "origin", landing.branch
    )
    _ = required(pushed)
    pr = open_pr(github, landing, body_file, wait)
    print(f"#{pr} opened for {landing.branch}", flush=True)
    wait_for_ci(landing, github, pr, head, wait)
    if git(
        str(landing.repo), "merge-base", "--is-ancestor", "origin/main", head
    ).returncode:
        message = "main moved; land again under a new name on the new main"
        raise LandingError(message, 3)
    landed = git(
        str(landing.repo), "push", "-q", "origin", f"{head}:refs/heads/main"
    )
    _ = required(landed)
    print(f"landed #{pr} at {head[:9]}", flush=True)
    try:
        github.comment(pr, landed_comment(LIBRARIAN_OUTCOMES, head))
    except LandingError as error:
        print(f"could not comment on #{pr}: {error}", flush=True)


def land(
    landing: Landing,
    github: GitHub,
    checks: Callable[[Path, str], Proof],
    wait: Callable[[], None],
    volume: Callable[[Path, str], str],
) -> None:
    _ = required(git(str(landing.repo), "fetch", "-q", "origin"))
    pushed = resolved(
        str(landing.repo), revision=f"refs/remotes/origin/{landing.branch}"
    )
    if (
        pushed
        and git(
            str(landing.repo),
            "merge-base",
            "--is-ancestor",
            pushed,
            "origin/main",
        ).returncode
        == 0
    ):
        print(f"{landing.branch} at {pushed[:9]} is on main", flush=True)
        clean(landing, "origin/main", dry_run=landing.title is None)
        return
    pick(landing)
    measure(landing, github, volume)
    proof = checks(landing.worktree, base(landing))
    head = prove(landing, proof.commands)
    print(f"CHECKED {head[:9]} {landing.branch}", flush=True)
    match landing.body:
        case None:
            planned = f"push {landing.branch} at {head[:9]}"
            print(
                f"dry run: would {planned}, open its PR and land it", flush=True
            )
            clean(landing, head, dry_run=True)
        case body_file:
            merge(landing, github, head, body_file, wait)
            clean(landing, head, dry_run=False)


def checks_in(worktree: Path, landing_base: str, *, dry_run: bool) -> Proof:
    match standards(worktree):
        case Path() as full:
            return proving(str(full), landing_base, dry_run=dry_run)
        case None:
            message = "no standards checkout to run the checks with"
            raise LandingError(message)


def parser() -> argparse.ArgumentParser:
    parsing = argparse.ArgumentParser(
        prog="lane land", description="Land reviewed lanes on main."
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
    common = git(
        str(Path.cwd()),
        "rev-parse",
        "--path-format=absolute",
        "--git-common-dir",
    )
    repo = Path(required(common)).parent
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
        Gh.open_pr, Gh.create_pr, Gh.pr_head, Gh.ci, Gh.comment, Gh.milestone
    )
    try:
        checking = partial(checks_in, dry_run=parsed.dry_run)
        land(landing, github, checking, wait_a_poll, engine_volume)
    except LandingError as error:
        print(error, file=sys.stderr)
        return error.code
    return 0
