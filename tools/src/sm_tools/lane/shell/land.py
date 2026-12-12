import argparse
import shutil
import subprocess
import sys
import time
from dataclasses import dataclass
from functools import partial
from pathlib import Path
lazy from collections.abc import Callable, Sequence

from checks.runtime import notes, process
from checks.runtime.git import git
from std import runtime
from std.collections import FrozenList
from std.effect import do
from std.result import Err, Ok, each
lazy from std.effect import Effect, Steps
lazy from std.result import Result

from sm_tools.ci.core.volume import change
from sm_tools.lane.core.land import (
    PENDING,
    POLL_SECONDS,
    POLLS,
    PR_TRIES,
    RUN_FIELDS,
    SUCCESS,
    VOLUME,
    Proof,
    Refused,
    UnreadableRuns,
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

type Failure = Refused | UnreadableRuns


@dataclass(frozen=True, slots=True)
class GitHub:
    open_pr: Callable[[str], Result[int | None, Refused]]
    create_pr: Callable[[str, str, Path], None]
    pr_head: Callable[[int], Result[str, Refused]]
    ci: Callable[[str, str], Result[WorkflowRun | None, Failure]]
    comment: Callable[[int, str], Result[object, Refused]]
    milestone: Callable[[int], Result[str, Refused]]


def gh(*arguments: str, timeout: int = GH_SECONDS) -> Result[str, Refused]:
    named = " ".join(arguments[:2])
    try:
        done = process.run("gh", *arguments, timeout=timeout)
    except process.TimedOutError:
        return Err(Refused(message=f"gh {named} timed out"))
    if done.returncode != 0:
        return Err(Refused(message=f"gh {named}: {done.stderr.strip()}"))
    return Ok(done.stdout)


def pr_number(listed: str) -> int | None:
    number = listed.strip()
    return int(number) if number else None


def said(refused: Refused) -> None:
    print(refused.message, flush=True)


class Gh:
    @staticmethod
    def open_pr(branch: str) -> Result[int | None, Refused]:
        listed = gh(
            "pr",
            "list",
            "--head",
            branch,
            "--json",
            "number",
            "--jq",
            ".[0].number",
        )
        return listed >> pr_number

    @staticmethod
    def create_pr(branch: str, title: str, body_file: Path) -> None:
        created = gh(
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
        _ = created.on_failure(said)

    @staticmethod
    def pr_head(pr: int) -> Result[str, Refused]:
        viewed = gh(
            "pr", "view", str(pr), "--json", "headRefOid", "--jq", ".headRefOid"
        )
        return viewed >> str.strip

    @staticmethod
    def ci(branch: str, head: str) -> Result[WorkflowRun | None, Failure]:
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
        return listing >> partial(ci_run, head=head)

    @staticmethod
    def milestone(number: int) -> Result[str, Refused]:
        return gh(
            "api",
            f"repos/{{owner}}/{{repo}}/milestones/{number}",
            "--jq",
            ".description",
        )

    @staticmethod
    def comment(pr: int, body: str) -> Result[str, Refused]:
        return gh("pr", "comment", str(pr), "--body", body)


def output(repo: Path, *arguments: str) -> Result[str, Refused]:
    done = git(str(repo), *arguments)
    if done.returncode != 0:
        message = f"git {' '.join(arguments)}: {done.stderr.strip()}"
        return Err(Refused(message=message))
    return Ok(done.stdout.strip())


def holds(repo: Path, *arguments: str) -> bool:
    return git(str(repo), *arguments).returncode == 0


def tip(repo: Path, ref: str) -> str | None:
    done = git(str(repo), "rev-parse", "-q", "--verify", f"{ref}^{{commit}}")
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


def base(landing: Landing) -> Result[str, Refused]:
    return output(
        landing.repo,
        "rev-parse",
        f"{landing.after or 'origin/main'}^{{commit}}",
    )


def added(landing: Landing, landing_base: str) -> Result[None, Refused]:
    worktree = landing.worktree
    try:
        status = add(
            landing.branch, worktree, landing_base, seed_dir(), landing.repo
        )
    except (OSError, subprocess.CalledProcessError) as error:
        message = f"could not add the landing worktree {worktree}: {error}"
        return Err(Refused(message=message))
    if status:
        message = f"could not add the landing worktree {worktree}"
        return Err(Refused(message=message))
    return Ok(None)


@do
def start(landing: Landing) -> Steps[None, Refused]:
    worktree = landing.worktree
    if not worktree.exists():
        landing_base = yield from base(landing)
        yield from added(landing, landing_base)
    elif tip(worktree, "CHERRY_PICK_HEAD"):
        message = f"finish or abort the cherry-pick in {worktree}, then run this again"
        yield from Err(Refused(message=message, status=2))


def picked_as_user(worktree: Path, commit: str) -> bool:
    command = ("git", "-C", str(worktree), "cherry-pick", "--ff", commit)
    return process.run(*command).returncode == 0


@do
def pick_one(worktree: Path, commit: str, lane: str) -> Steps[None, Refused]:
    if picked_as_user(worktree, commit):
        print(f"picked {commit[:9]} {lane}", flush=True)
        return
    unmerged = yield from output(
        worktree, "diff", "--name-only", "--diff-filter=U"
    )
    files = unmerged.split()
    if (
        not files
        and tip(worktree, "CHERRY_PICK_HEAD")
        and holds(worktree, "diff", "--cached", "--quiet")
    ):
        _ = yield from output(worktree, "cherry-pick", "--skip")
        print(
            f"skipped {commit[:9]} {lane}: main already has its change",
            flush=True,
        )
        return
    yield from Err(conflict(commit, lane, files, worktree))


@do
def pick(landing: Landing) -> Steps[None, Refused]:
    yield from start(landing)
    worktree = landing.worktree
    landing_base = yield from base(landing)
    picked = yield from identity(worktree, f"{landing_base}..HEAD")
    for lane in landing.lanes:
        picked |= yield from identity(worktree, f"origin/{lane}..origin/main")
        revisions = yield from output(
            worktree,
            "rev-list",
            "--reverse",
            "--right-only",
            "--cherry-pick",
            f"HEAD...origin/{lane}",
        )
        for commit in revisions.split():
            commit_identity = yield from identity(worktree, f"{commit}^!")
            if commit_identity <= picked:
                continue
            yield from pick_one(worktree, commit, lane)


def checked(command: Sequence[str], *, worktree: Path) -> Result[None, Refused]:
    done = subprocess.run(command, cwd=worktree, check=False)
    if done.returncode != 0:
        return Err(Refused(message=failed_check(command, done.returncode)))
    return Ok(None)


@do
def prove(
    landing: Landing, commands: Sequence[Sequence[str]]
) -> Steps[str, Refused]:
    _ = yield from each(partial(checked, worktree=landing.worktree))(commands)
    return (yield from output(landing.worktree, "rev-parse", "HEAD"))


def engine_volume(worktree: Path, landing_base: str) -> Result[str, Refused]:
    done = subprocess.run(
        (*VOLUME, landing_base),
        cwd=worktree,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        message = f"{' '.join(VOLUME)} failed with status {done.returncode}: {done.stderr.strip()}"
        return Err(Refused(message=message))
    return Ok(done.stdout)


def body_text(body_file: Path) -> Result[str, Refused]:
    try:
        return Ok(body_file.read_text(encoding="utf-8"))
    except OSError as error:
        message = f"could not read the body {body_file}: {error}"
        return Err(Refused(message=message))


type Volume = Callable[[Path, str], Result[str, Refused]]


@do
def engine_change(
    landing: Landing, volume: Volume, revision: str
) -> Steps[tuple[str, int], Refused]:
    measured = yield from volume(landing.worktree, revision)
    match change(measured):
        case None:
            print(measured, end="", flush=True)
            return (yield from Err(unmeasured(revision)))
        case grown:
            return measured, grown


@do
def hold_budget(
    landing: Landing, github: GitHub, volume: Volume, own: int
) -> Steps[None, Refused]:
    if landing.body_file is None:
        message = "no --body-file, so no milestone to measure against"
        return (yield from Err(Refused(message=message)))
    body = yield from body_text(landing.body_file)
    match (yield from named_milestone(body)):
        case None:
            yield from unbudgeted(own)
        case number:
            description = yield from github.milestone(number)
            plan = yield from budget(number, description)
            _, running = yield from engine_change(landing, volume, plan.start)
            print(standing(plan, running, own), flush=True)
            yield from over_budget(plan, running, own)


def kept_for_dry_run(
    refused: Refused, *, landing: Landing
) -> Result[None, Refused]:
    if landing.body is not None:
        return Err(refused)
    print(f"dry run: {refused.message}", flush=True)
    return Ok(None)


@do
def measure(
    landing: Landing, github: GitHub, volume: Volume
) -> Steps[None, Refused]:
    landing_base = yield from base(landing)
    measured, own = yield from engine_change(landing, volume, landing_base)
    print(measured, end="", flush=True)
    yield from hold_budget(landing, github, volume, own) | partial(
        kept_for_dry_run, landing=landing
    )


@do
def open_pr(
    github: GitHub, landing: Landing, body_file: Path, wait: Callable[[], None]
) -> Steps[int, Refused]:
    for _ in range(PR_TRIES):
        pr = yield from github.open_pr(landing.branch)
        if pr is not None:
            return pr
        github.create_pr(landing.branch, landing.title or "", body_file)
        wait()
    message = f"no PR for {landing.branch} after {PR_TRIES} tries"
    return (yield from Err(Refused(message=message)))


@do
def ci_now(
    landing: Landing, github: GitHub, pr: int, head: str
) -> Steps[WorkflowRun | None, Failure]:
    _ = yield from output(landing.repo, "fetch", "-q", "origin")
    if landing.after and not holds(
        landing.repo,
        "merge-base",
        "--is-ancestor",
        landing.after,
        "origin/main",
    ):
        print(f"#{pr} waits for {landing.after[:9]} to land", flush=True)
        return None
    if (yield from github.pr_head(pr)) != head:
        print(f"#{pr} waits for GitHub to show {head[:9]}", flush=True)
        return None
    run = yield from github.ci(landing.branch, head)
    state = run.conclusion if run and run.status == "completed" else PENDING
    print(f"#{pr} {head[:9]} ci={state}", flush=True)
    return run


def not_ready(refused: Refused, *, pr: int) -> None:
    print(f"#{pr} is not ready: {refused.message}", flush=True)


def polled_ci(
    landing: Landing, github: GitHub, pr: int, head: str
) -> Effect[WorkflowRun | None, UnreadableRuns]:
    return ci_now(landing, github, pr, head).on(Refused) | partial(
        not_ready, pr=pr
    )


def finished(run: WorkflowRun, head: str) -> Result[None, Refused]:
    if run.conclusion != SUCCESS:
        message = (
            f"the CI run on {head[:9]} ended {run.conclusion}; read its log"
        )
        return Err(Refused(message=message, status=4))
    return Ok(None)


@do
def wait_for_ci(
    landing: Landing,
    github: GitHub,
    pr: int,
    head: str,
    wait: Callable[[], None],
) -> Steps[None, Failure]:
    for _ in range(POLLS):
        run = yield from polled_ci(landing, github, pr, head)
        if run and run.status == "completed" and run.conclusion != PENDING:
            return (yield from finished(run, head))
        wait()
    return (yield from Err(Refused(message=f"#{pr} timed out", status=5)))


@do
def remove_worktree(repo: Path, path: Path) -> Steps[None, Refused]:
    shutil.rmtree(path / "target", ignore_errors=True)
    _ = yield from output(repo, "worktree", "remove", "--force", str(path))
    _ = yield from output(repo, "worktree", "prune")


@do
def clean_local(
    repo: Path, branch: str, path: Path | None, target: str, *, dry_run: bool
) -> Steps[bool, Refused]:
    local = tip(repo, f"refs/heads/{branch}")
    if local and on((yield from output(repo, "cherry", target, local))):
        return (
            yield from remove_local(repo, branch, path, local, dry_run=dry_run)
        )
    if local:
        print(f"kept {branch}: {local[:9]} is not on main", flush=True)
    return True


@do
def remove_local(
    repo: Path, branch: str, path: Path | None, local: str, *, dry_run: bool
) -> Steps[bool, Refused]:
    verb = "would remove" if dry_run else "removed"
    if path:
        status = yield from output(
            path,
            "status",
            "--porcelain",
            "--ignored=matching",
            "--untracked-files=all",
        )
        if reason := held(status):
            print(f"kept {path}: {reason}", flush=True)
            return False
        if not dry_run:
            yield from remove_worktree(repo, path)
        print(f"{verb} worktree {path}", flush=True)
    if not dry_run:
        _ = yield from output(
            repo, "update-ref", "-d", f"refs/heads/{branch}", local
        )
    print(f"{verb} {branch} at {local[:9]}", flush=True)
    return True


@do
def clean_remote(
    repo: Path, branch: str, target: str, *, dry_run: bool
) -> Steps[None, Refused]:
    verb = "would remove" if dry_run else "removed"
    remote = tip(repo, f"refs/remotes/origin/{branch}")
    if not remote:
        return
    if not on((yield from output(repo, "cherry", target, remote))):
        print(f"kept origin/{branch}: {remote[:9]} is not on main", flush=True)
        return
    if not dry_run:
        _ = yield from output(
            repo,
            "push",
            "-q",
            f"--force-with-lease=refs/heads/{branch}:{remote}",
            "origin",
            "--delete",
            branch,
        )
    print(f"{verb} origin/{branch} at {remote[:9]}", flush=True)


@do
def clean(
    landing: Landing, target: str, *, dry_run: bool
) -> Steps[None, Refused]:
    repo = landing.repo
    listing = yield from output(repo, "worktree", "list", "--porcelain")
    checkouts = worktrees(listing)
    for branch in (*landing.lanes, landing.branch):
        path = checkouts.get(branch)
        if (
            yield from clean_local(
                repo,
                branch,
                Path(path) if path else None,
                target,
                dry_run=dry_run,
            )
        ):
            yield from clean_remote(repo, branch, target, dry_run=dry_run)


def uncommented(refused: Refused, *, pr: int) -> None:
    print(f"could not comment on #{pr}: {refused.message}", flush=True)


@do
def merge(
    landing: Landing,
    github: GitHub,
    head: str,
    body_file: Path,
    wait: Callable[[], None],
) -> Steps[None, Failure]:
    _ = yield from output(
        landing.worktree, "push", "-q", "-u", "origin", landing.branch
    )
    pr = yield from open_pr(github, landing, body_file, wait)
    print(f"#{pr} opened for {landing.branch}", flush=True)
    yield from wait_for_ci(landing, github, pr, head, wait)
    if not holds(
        landing.repo, "merge-base", "--is-ancestor", "origin/main", head
    ):
        message = "main moved; land again under a new name on the new main"
        return (yield from Err(Refused(message=message, status=3)))
    _ = yield from output(
        landing.repo, "push", "-q", "origin", f"{head}:refs/heads/main"
    )
    print(f"landed #{pr} at {head[:9]}", flush=True)
    commented = github.comment(pr, landed_comment(notes.REF, head))
    _ = yield from commented | partial(uncommented, pr=pr)


type Checks = Callable[[Path, str], Result[Proof, Refused]]


@do
def land(
    landing: Landing,
    github: GitHub,
    checks: Checks,
    wait: Callable[[], None],
    volume: Volume,
) -> Steps[None, Failure]:
    _ = yield from output(landing.repo, "fetch", "-q", "origin")
    pushed = tip(landing.repo, f"refs/remotes/origin/{landing.branch}")
    if pushed and holds(
        landing.repo, "merge-base", "--is-ancestor", pushed, "origin/main"
    ):
        print(f"{landing.branch} at {pushed[:9]} is on main", flush=True)
        yield from clean(landing, "origin/main", dry_run=landing.title is None)
        return
    yield from pick(landing)
    yield from measure(landing, github, volume)
    landing_base = yield from base(landing)
    proof = yield from checks(landing.worktree, landing_base)
    head = yield from prove(landing, proof.commands)
    print(f"CHECKED {head[:9]} {landing.branch}", flush=True)
    match landing.body:
        case None:
            planned = f"push {notes.REF} and {landing.branch} at {head[:9]}"
            print(
                f"dry run: would {planned}, open its PR and land it", flush=True
            )
            yield from clean(landing, head, dry_run=True)
        case body_file:
            _ = yield from prove(landing, (proof.push,))
            yield from merge(landing, github, head, body_file, wait)
            yield from clean(landing, head, dry_run=False)


def checks_in(worktree: Path, landing_base: str) -> Result[Proof, Refused]:
    match standards(worktree):
        case Path() as full:
            return Ok(proving(str(full), landing_base))
        case None:
            message = "no standards checkout to run the checks with"
            return Err(Refused(message=message))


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


GITHUB = GitHub(
    Gh.open_pr, Gh.create_pr, Gh.pr_head, Gh.ci, Gh.comment, Gh.milestone
)


@do
def landed_from(parsed: Arguments) -> Steps[None, Failure]:
    common = yield from output(
        Path.cwd(), "rev-parse", "--path-format=absolute", "--git-common-dir"
    )
    landing = Landing(
        Path(common).parent,
        parsed.name,
        FrozenList(parsed.lanes),
        parsed.after,
        None if parsed.dry_run else parsed.title,
        parsed.body_file,
    )
    yield from land(landing, GITHUB, checks_in, wait_a_poll, engine_volume)


def exit_status(found: Result[None, Failure]) -> int:
    match found:
        case Ok():
            return 0
        case Err(Refused() as refused):
            print(refused.message, file=sys.stderr)
            return refused.status
        case Err(unreadable):
            print(unreadable.message, file=sys.stderr)
            return 1


def run(arguments: Sequence[str]) -> int:
    parsing = parser()
    parsed = parsing.parse_args(arguments, namespace=Arguments())
    if not parsed.dry_run and not (parsed.title and parsed.body_file):
        parsing.error("--title and --body-file are required unless --dry-run")
    landed = landed_from(parsed)
    return exit_status(runtime.run(landed))


def main() -> int:
    return run(sys.argv[1:])
