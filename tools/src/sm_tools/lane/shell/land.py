import sys
from argparse import ArgumentParser
from functools import partial
from itertools import accumulate, islice
from pathlib import Path
from shutil import rmtree
from subprocess import CalledProcessError, TimeoutExpired
from time import sleep
from typing import Protocol, final
lazy from collections.abc import Callable

from checks.runtime import process
from checks.runtime.git import resolved
from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, catching
lazy from checks.runtime.process import ProcessResult
lazy from std.collections import ReadableSequence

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
    Budget,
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
from sm_tools.lane.shell.worktree import (
    BuildResources,
    add,
    build_resources,
    identity,
    standards,
)
from sm_tools.shell.git import git
from sm_tools.shell.process import streamed, timed


class GitHub(Protocol):
    def open_pr(self, branch: str) -> int | None: ...

    def create_pr(
        self, branch: str, *, title: str, body_file: Path
    ) -> None: ...

    def pr_head(self, pr: int) -> str: ...

    def ci(self, branch: str, *, head: str) -> WorkflowRun | None: ...

    def comment(self, pr: int, *, body: str) -> None: ...

    def milestone(self, number: int) -> str: ...


@final
@record
class Revision:
    worktree: Path
    base: str


type Checks = Callable[[Revision], Proof]
type Volume = Callable[[Revision], str]


def say(text: str, *, end: str = "\n") -> None:
    _ = sys.stdout.write(f"{text}{end}")
    _ = sys.stdout.flush()


def gh(*arguments: str, timeout: int = GH_SECONDS) -> str:
    spoken = catching(TimeoutExpired)(timed)("gh", *arguments, timeout=timeout)
    if isinstance(spoken, Err):
        message = f"gh {' '.join(arguments[:2])} timed out"
        raise LandingError(message) from spoken.error
    done = spoken.value
    if done.returncode != 0:
        message = f"gh {' '.join(arguments[:2])}: {done.stderr.strip()}"
        raise LandingError(message)
    return done.stdout


@final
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
    def create_pr(branch: str, *, title: str, body_file: Path) -> None:
        created = catching(LandingError)(gh)(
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
        if isinstance(created, Err):
            say(str(created.error))

    @staticmethod
    def pr_head(pr: int) -> str:
        return gh(
            "pr", "view", str(pr), "--json", "headRefOid", "--jq", ".headRefOid"
        ).strip()

    @staticmethod
    def ci(branch: str, *, head: str) -> WorkflowRun | None:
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
        return ci_run(listing, head=head)

    @staticmethod
    def milestone(number: int) -> str:
        return gh(
            "api",
            f"repos/{{owner}}/{{repo}}/milestones/{number}",
            "--jq",
            ".description",
        )

    @staticmethod
    def comment(pr: int, *, body: str) -> None:
        _ = gh("pr", "comment", str(pr), "--body", body)


def required(result: ProcessResult) -> str:
    checked = catching(CalledProcessError)(result.check_returncode)()
    if isinstance(checked, Err):
        message = f"{checked.error}: {result.stderr.strip()}"
        raise LandingError(message) from checked.error
    return result.stdout.strip()


def output(repo: Path, *arguments: str) -> str:
    return required(git(str(repo), *arguments))


def holds(repo: Path, *arguments: str) -> bool:
    return git(str(repo), *arguments).returncode == 0


def tip(repo: Path, *, ref: str) -> str | None:
    return resolved(str(repo), revision=ref)


@final
@record
class Landing:
    repo: Path
    name: str
    lanes: FrozenList[str]
    after: str | None
    title: str | None = None
    body_file: Path | None = None
    scratch_root: Path | None = None
    resources: BuildResources | None = None

    @property
    def branch(self) -> str:
        return f"land/{self.name}"

    @property
    def body(self) -> Path | None:
        return self.body_file if self.title is not None else None

    @property
    def worktree(self) -> Path:
        return (self.scratch_root or scratch()) / "collab" / f"land-{self.name}"


def base(landing: Landing) -> str:
    revision = git(
        str(landing.repo),
        "rev-parse",
        f"{landing.after or 'origin/main'}^{{commit}}",
    )
    return required(revision)


@catching(OSError, CalledProcessError)
def add_landing_worktree(landing: Landing) -> int:
    return add(
        landing.branch,
        path=landing.worktree,
        base=base(landing),
        resources=landing.resources or build_resources(),
        repo=landing.repo,
    )


def start(landing: Landing) -> None:
    worktree = landing.worktree
    if not worktree.exists():
        added = add_landing_worktree(landing)
        if isinstance(added, Err):
            message = (
                f"could not add the landing worktree {worktree}: {added.error}"
            )
            raise LandingError(message) from added.error
        if added.value:
            message = f"could not add the landing worktree {worktree}"
            raise LandingError(message)
    elif resolved(str(worktree), revision="CHERRY_PICK_HEAD"):
        message = f"finish or abort the cherry-pick in {worktree}, then run this again"
        raise LandingError(message, 2)


def picked_as_user(worktree: Path, *, commit: str) -> bool:
    done = process.run("git", "cherry-pick", "--ff", commit, cwd=str(worktree))
    return done.returncode == 0


def pick_one(worktree: Path, *, commit: str, lane: str) -> None:
    if picked_as_user(worktree, commit=commit):
        say(f"picked {commit[:9]} {lane}")
        return
    unmerged = git(str(worktree), "diff", "--name-only", "--diff-filter=U")
    files = required(unmerged).split()
    if (
        not files
        and tip(worktree, ref="CHERRY_PICK_HEAD")
        and holds(worktree, "diff", "--cached", "--quiet")
    ):
        _ = output(worktree, "cherry-pick", "--skip")
        say(f"skipped {commit[:9]} {lane}: main already has its change")
        return
    raise conflict(commit, lane=lane, files=files, worktree=worktree)


@final
@record
class Picking:
    lane: str
    picked: FrozenOrderedSet[str]


def pick(landing: Landing) -> None:
    start(landing)
    worktree = landing.worktree

    def picking(previous: Picking, lane: str) -> Picking:
        return Picking(
            lane=lane,
            picked=previous.picked
            | identity(worktree, revisions=f"origin/{lane}..origin/main"),
        )

    first = Picking(
        lane="", picked=identity(worktree, revisions=f"{base(landing)}..HEAD")
    )
    for step in islice(
        accumulate(landing.lanes, picking, initial=first), 1, None
    ):
        pick_lane(worktree, step=step)


def pick_lane(worktree: Path, *, step: Picking) -> None:
    revisions = output(
        worktree,
        "rev-list",
        "--reverse",
        "--right-only",
        "--cherry-pick",
        f"HEAD...origin/{step.lane}",
    )
    for commit in revisions.split():
        if identity(worktree, revisions=f"{commit}^!") <= step.picked:
            continue
        pick_one(worktree, commit=commit, lane=step.lane)


def prove(
    landing: Landing, *, commands: ReadableSequence[ReadableSequence[str]]
) -> str:
    for command in commands:
        status = streamed(*command, cwd=str(landing.worktree))
        if status != 0:
            raise LandingError(failed_check(command, status))
    return required(git(str(landing.worktree), "rev-parse", "HEAD"))


def engine_volume(revision: Revision) -> str:
    done = process.run(*VOLUME, revision.base, cwd=str(revision.worktree))
    if done.returncode != 0:
        message = f"{' '.join(VOLUME)} failed with status {done.returncode}: {done.stderr.strip()}"
        raise LandingError(message)
    return done.stdout


def body_text(body_file: Path) -> str:
    found = catching(OSError)(body_file.read_text)(encoding="utf-8")
    if isinstance(found, Err):
        message = f"could not read the body {body_file}: {found.error}"
        raise LandingError(message) from found.error
    return found.value


def engine_change(
    landing: Landing, *, volume: Volume, revision: str
) -> tuple[str, int]:
    measured = volume(Revision(worktree=landing.worktree, base=revision))
    grown = change(measured)
    if grown is None:
        say(measured, end="")
        raise unmeasured(revision)
    return measured, grown


def milestone_budget(number: int, *, github: GitHub) -> Budget:
    match found := budget(number, description=github.milestone(number)):
        case Ok(plan):
            return plan
        case _:
            raise found.error


def budget_refusal(
    landing: Landing, *, github: GitHub, volume: Volume, own: int
) -> LandingError | None:
    if landing.body_file is None:
        message = "no --body-file, so no milestone to measure against"
        raise LandingError(message)
    match named := named_milestone(body_text(landing.body_file)):
        case Ok(number) if number is not None:
            plan = milestone_budget(number, github=github)
            return running_refusal(landing, plan=plan, volume=volume, own=own)
        case Ok():
            return unbudgeted(own)
        case _:
            raise named.error


def running_refusal(
    landing: Landing, *, plan: Budget, volume: Volume, own: int
) -> LandingError | None:
    _, running = engine_change(landing, volume=volume, revision=plan.start)
    say(standing(plan, running=running, own=own))
    return over_budget(plan, running=running, own=own)


def hold_budget(
    landing: Landing, *, github: GitHub, volume: Volume, own: int
) -> None:
    refused = budget_refusal(landing, github=github, volume=volume, own=own)
    if refused is not None:
        raise refused


def dry_run_refusal(landing: Landing, *, refused: LandingError) -> None:
    if landing.body is not None:
        raise refused
    say(f"dry run: {refused}")


def measure(landing: Landing, *, github: GitHub, volume: Volume) -> None:
    measured, own = engine_change(
        landing, volume=volume, revision=base(landing)
    )
    say(measured, end="")
    reserved = catching(LandingError)(hold_budget)(
        landing, github=github, volume=volume, own=own
    )
    if isinstance(reserved, Err):
        dry_run_refusal(landing, refused=reserved.error)


def open_pr(
    landing: Landing,
    *,
    github: GitHub,
    body_file: Path,
    wait: Callable[[], None],
) -> int:
    for _ in range(PR_TRIES):
        pr = github.open_pr(landing.branch)
        if pr is not None:
            return pr
        github.create_pr(
            landing.branch, title=landing.title or "", body_file=body_file
        )
        wait()
    message = f"no PR for {landing.branch} after {PR_TRIES} tries"
    raise LandingError(message)


def ci_now(
    landing: Landing, *, github: GitHub, pr: int, head: str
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
        say(f"#{pr} waits for {landing.after[:9]} to land")
        return None
    if github.pr_head(pr) != head:
        say(f"#{pr} waits for GitHub to show {head[:9]}")
        return None
    run = github.ci(landing.branch, head=head)
    state = run.conclusion if run and run.status == "completed" else PENDING
    say(f"#{pr} {head[:9]} ci={state}")
    return run


def polled_ci(
    landing: Landing, *, github: GitHub, pr: int, head: str
) -> WorkflowRun | None:
    status = catching(LandingError)(ci_now)(
        landing, github=github, pr=pr, head=head
    )
    if isinstance(status, Ok):
        return status.value
    error = status.error
    if isinstance(error, RunListingError):
        raise error
    say(f"#{pr} is not ready: {error}")
    return None


def finished(run: WorkflowRun, *, head: str) -> None:
    if run.conclusion != SUCCESS:
        message = (
            f"the CI run on {head[:9]} ended {run.conclusion}; read its log"
        )
        raise LandingError(message, 4)


def wait_for_ci(
    landing: Landing,
    *,
    github: GitHub,
    pr: int,
    head: str,
    wait: Callable[[], None],
) -> None:
    for _ in range(POLLS):
        run = polled_ci(landing, github=github, pr=pr, head=head)
        if run and run.status == "completed" and run.conclusion != PENDING:
            finished(run, head=head)
            return
        wait()
    message = f"#{pr} timed out"
    raise LandingError(message, 5)


def remove_worktree(repo: Path, *, path: Path) -> None:
    rmtree(path / "target", ignore_errors=True)
    _ = output(repo, "worktree", "remove", "--force", str(path))
    _ = output(repo, "worktree", "prune")


def clean_local(
    repo: Path, *, branch: str, path: Path | None, target: str, dry_run: bool
) -> bool:
    local = tip(repo, ref=f"refs/heads/{branch}")
    if local and on(output(repo, "cherry", target, local)):
        return remove_local(
            repo, branch=branch, path=path, local=local, dry_run=dry_run
        )
    if local:
        say(f"kept {branch}: {local[:9]} is not on main")
    return True


def remove_local(
    repo: Path, *, branch: str, path: Path | None, local: str, dry_run: bool
) -> bool:
    verb = "would remove" if dry_run else "removed"
    if reason := (
        held(
            output(
                path,
                "status",
                "--porcelain",
                "--ignored=matching",
                "--untracked-files=all",
            )
        )
        if path
        else None
    ):
        say(f"kept {path}: {reason}")
        return False
    if path:
        if not dry_run:
            remove_worktree(repo, path=path)
        say(f"{verb} worktree {path}")
    if not dry_run:
        _ = output(repo, "update-ref", "-d", f"refs/heads/{branch}", local)
    say(f"{verb} {branch} at {local[:9]}")
    return True


def clean_remote(
    repo: Path, *, branch: str, target: str, dry_run: bool
) -> None:
    verb = "would remove" if dry_run else "removed"
    remote = tip(repo, ref=f"refs/remotes/origin/{branch}")
    if not remote:
        return
    if not on(output(repo, "cherry", target, remote)):
        say(f"kept origin/{branch}: {remote[:9]} is not on main")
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
    say(f"{verb} origin/{branch} at {remote[:9]}")


def clean(landing: Landing, *, target: str, dry_run: bool) -> None:
    repo = landing.repo
    listed = git(str(repo), "worktree", "list", "--porcelain")
    checkouts = worktrees(required(listed))
    for branch in (*landing.lanes, landing.branch):
        path = checkouts.get(branch)
        if clean_local(
            repo,
            branch=branch,
            path=Path(path) if path else None,
            target=target,
            dry_run=dry_run,
        ):
            clean_remote(repo, branch=branch, target=target, dry_run=dry_run)


def merge(
    landing: Landing,
    *,
    github: GitHub,
    head: str,
    body_file: Path,
    wait: Callable[[], None],
) -> None:
    _ = output(landing.worktree, "push", "-q", "-u", "origin", landing.branch)
    pr = open_pr(landing, github=github, body_file=body_file, wait=wait)
    say(f"#{pr} opened for {landing.branch}")
    wait_for_ci(landing, github=github, pr=pr, head=head, wait=wait)
    if not holds(
        landing.repo, "merge-base", "--is-ancestor", "origin/main", head
    ):
        message = "main moved; land again under a new name on the new main"
        raise LandingError(message, 3)
    _ = output(landing.repo, "push", "-q", "origin", f"{head}:refs/heads/main")
    say(f"landed #{pr} at {head[:9]}")
    comment = catching(LandingError)(github.comment)(
        pr, body=landed_comment(LIBRARIAN_OUTCOMES, head=head)
    )
    if isinstance(comment, Err):
        say(f"could not comment on #{pr}: {comment.error}")


def land(
    landing: Landing,
    *,
    github: GitHub,
    checks: Checks,
    wait: Callable[[], None],
    volume: Volume,
) -> None:
    _ = output(landing.repo, "fetch", "-q", "origin")
    pushed = tip(landing.repo, ref=f"refs/remotes/origin/{landing.branch}")
    if pushed and holds(
        landing.repo, "merge-base", "--is-ancestor", pushed, "origin/main"
    ):
        say(f"{landing.branch} at {pushed[:9]} is on main")
        clean(landing, target="origin/main", dry_run=landing.title is None)
        return
    pick(landing)
    measure(landing, github=github, volume=volume)
    proof = checks(Revision(worktree=landing.worktree, base=base(landing)))
    head = prove(landing, commands=proof.commands)
    say(f"CHECKED {head[:9]} {landing.branch}")
    match landing.body:
        case None:
            planned = f"push {landing.branch} at {head[:9]}"
            say(f"dry run: would {planned}, open its PR and land it")
            clean(landing, target=head, dry_run=True)
        case body_file:
            merge(
                landing,
                github=github,
                head=head,
                body_file=body_file,
                wait=wait,
            )
            clean(landing, target=head, dry_run=False)


def checks_in(revision: Revision, *, dry_run: bool) -> Proof:
    match standards(revision.worktree):
        case Path() as full:
            return proving(str(full), revision.base, dry_run=dry_run)
        case None:
            message = "no standards checkout to run the checks with"
            raise LandingError(message)


def parser() -> ArgumentParser:
    parsing = ArgumentParser(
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
    sleep(POLL_SECONDS)


@final
class Arguments:
    name: str = ""
    lanes: ReadableSequence[str] = ()
    after: str | None = None
    title: str | None = None
    body_file: Path | None = None
    dry_run: bool = False


def run(arguments: ReadableSequence[str]) -> int:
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
        repo=repo,
        name=parsed.name,
        lanes=FrozenList(parsed.lanes),
        after=parsed.after,
        title=title,
        body_file=parsed.body_file,
    )
    checking = partial(checks_in, dry_run=parsed.dry_run)
    completed = catching(LandingError)(land)(
        landing,
        github=Gh(),
        checks=checking,
        wait=wait_a_poll,
        volume=engine_volume,
    )
    if isinstance(completed, Err):
        _ = sys.stderr.write(f"{completed.error}\n")
        return completed.error.code
    return 0
