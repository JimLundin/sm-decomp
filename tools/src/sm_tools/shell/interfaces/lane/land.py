import sys
from functools import partial
from itertools import accumulate, islice
from pathlib import Path
from subprocess import CalledProcessError, TimeoutExpired
from time import sleep
from typing import Annotated, Literal, Protocol, final
lazy from collections.abc import Callable

import standards_cli.arguments
from checks.runtime import process
from checks.runtime.git import resolved
from standards_cli.schema import Flag, Help, Positional
from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, catching
lazy from checks.runtime.process import ProcessResult
lazy from std.collections import OrderedSequence

from sm_tools.core.ci.proof import PENDING, SUCCESS, Target
from sm_tools.core.lane.land import (
    POLL_SECONDS,
    POLLS,
    PR_TRIES,
    VOLUME,
    LandingError,
    Proof,
    RunListingError,
    conflict,
    failed_check,
    held,
    landed_comment,
    on,
    proving,
    worktrees,
)
from sm_tools.core.lane.worktree import GH_SECONDS
from sm_tools.shell.application.io import (
    current_directory,
    file_task,
    is_directory,
)
from sm_tools.shell.application.lane.github import (
    REVIEW_QUERY,
    PullRequest,
    acceptance,
    pull_request,
)
from sm_tools.shell.application.process import streamed, timed
from sm_tools.shell.interfaces.git import git
from sm_tools.shell.interfaces.lane.scratch import scratch
from sm_tools.shell.interfaces.lane.worktree import (
    BuildResources,
    add,
    build_resources,
    checkout_change,
    git_lock_blocker,
    identity,
    nested_checkout_blocker,
    standards,
)
from sm_tools.shell.interfaces.worktree_lock import gate_available


class GitHub(Protocol):
    def open_pr(self, branch: str) -> int | None: ...

    def create_pr(
        self,
        branch: str,
        *,
        title: str,
        body_file: Path,
    ) -> None: ...

    def ci(self, target: Target) -> str: ...

    def comment(self, pr: int, *, body: str) -> None: ...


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
    match spoken := catching(TimeoutExpired)(timed)(
        "gh", *arguments, timeout=timeout
    ):
        case Err():
            message = f"gh {' '.join(arguments[:2])} timed out"
            raise LandingError(message) from spoken.error
        case _:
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
        match created := catching(LandingError)(gh)(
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
        ):
            case Err():
                say(str(created.error))
            case _:
                pass

    @staticmethod
    def ci(target: Target) -> str:
        owner, _, name = target.repository.partition("/")

        def review() -> PullRequest:
            return pull_request(
                gh(
                    "api",
                    "graphql",
                    "-f",
                    f"query={REVIEW_QUERY}",
                    "-F",
                    f"owner={owner}",
                    "-F",
                    f"name={name}",
                    "-F",
                    f"number={target.number}",
                    "--jq",
                    ".data.repository.pullRequest",
                )
            )

        def read(endpoint: str) -> bytes:
            return gh("api", f"repos/{target.repository}/{endpoint}").encode()

        return acceptance(review, read, target=target)

    @staticmethod
    def comment(pr: int, *, body: str) -> None:
        _ = gh("pr", "comment", str(pr), "--body", body)


def required(result: ProcessResult) -> str:
    match checked := catching(CalledProcessError)(result.check_returncode)():
        case Err():
            message = f"{checked.error}: {result.stderr.strip()}"
            raise LandingError(message) from checked.error
        case _:
            return result.stdout.strip()


def output(repo: Path, *arguments: str) -> str:
    result = git(str(repo), *arguments)
    return required(result)


def holds(repo: Path, *arguments: str) -> bool:
    return git(str(repo), *arguments).returncode == 0


def tip(repo: Path, *, ref: str) -> str | None:
    return resolved(repo, revision=ref)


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
    if not file_task(worktree.exists):
        added = add_landing_worktree(landing)
        match added:
            case Err():
                message = f"could not add the landing worktree {worktree}: {added.error}"
                raise LandingError(message) from added.error
            case _:
                pass
        if added.value:
            message = f"could not add the landing worktree {worktree}"
            raise LandingError(message)
    elif resolved(worktree, revision="CHERRY_PICK_HEAD"):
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
    raise conflict(
        commit, lane=lane, files=FrozenList.of(files), worktree=worktree
    )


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


def clean_head(landing: Landing) -> str:
    tree = landing.worktree
    if output(tree, "branch", "--show-current") != landing.branch or output(
        tree, "status", "--porcelain"
    ):
        message = f"expected clean {landing.branch} in {tree}"
        raise LandingError(message)
    return output(tree, "rev-parse", "HEAD")


def prove(
    landing: Landing,
    *,
    commands: OrderedSequence[OrderedSequence[str]],
) -> str:
    head = clean_head(landing)
    for command in commands:
        status = streamed(*command, cwd=landing.worktree)
        if status != 0:
            raise LandingError(failed_check(command, status))
    if clean_head(landing) != head:
        message = "landing head changed during local checks"
        raise LandingError(message)
    return head


def engine_volume(revision: Revision) -> str:
    done = process.run(*VOLUME, revision.base, cwd=str(revision.worktree))
    if done.returncode != 0:
        message = f"{' '.join(VOLUME)} failed with status {done.returncode}: {done.stderr.strip()}"
        raise LandingError(message)
    return done.stdout


def report_volume(revision: Revision, *, volume: Volume) -> None:
    match measured := catching(LandingError)(volume)(revision):
        case Err():
            say(f"could not report engine volume: {measured.error}")
            return
        case _:
            say(measured.value, end="")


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


def require_base(repo: Path, *, expected: str, head: str) -> None:
    current = output(repo, "rev-parse", "origin/main")
    if current != expected or not holds(
        repo,
        "--no-replace-objects",
        "merge-base",
        "--is-ancestor",
        expected,
        head,
    ):
        message = "main moved; land again under a new name on the new main"
        raise LandingError(message, 3)


def wait_for_base(
    landing: Landing,
    *,
    expected: str,
    head: str,
    wait: Callable[[], None],
) -> None:
    for _ in range(POLLS):
        _ = output(landing.repo, "fetch", "-q", "origin")
        current = output(landing.repo, "rev-parse", "origin/main")
        if (
            not landing.after
            or current == expected
            or not holds(
                landing.repo, "merge-base", "--is-ancestor", current, expected
            )
        ):
            require_base(landing.repo, expected=expected, head=head)
            return
        say(f"{landing.branch} waits for {expected[:9]} to land")
        wait()
    message = f"{landing.branch} timed out waiting for {expected[:9]}"
    raise LandingError(message, 5)


def wait_for_ci(
    landing: Landing,
    *,
    github: GitHub,
    target: Target,
    wait: Callable[[], None],
) -> None:
    for _ in range(POLLS):
        fetched = git(str(landing.repo), "fetch", "-q", "origin")
        if fetched.returncode:
            say(f"#{target.number} fetch failed: {fetched.stderr.strip()}")
        else:
            require_base(landing.repo, expected=target.base, head=target.head)
            match result := catching(LandingError)(github.ci)(target):
                case Ok(state) if state == SUCCESS:
                    return
                case Ok(state) if state == PENDING:
                    say(
                        f"#{target.number} waits for GitHub to show approval and checks on {target.head[:9]}"
                    )
                case Ok(state):
                    message = f"#{target.number} cannot land {target.head[:9]}: {state}"
                    raise LandingError(message, 4)
                case Err(RunListingError() as invalid):
                    raise invalid
                case _:
                    say(f"#{target.number} is not ready: {result.error}")
        wait()
    message = f"#{target.number} timed out"
    raise LandingError(message, 5)


def cleanup_blocker(path: Path, *, branch: str, local: str) -> str | None:
    if reason := git_lock_blocker(path):
        return reason
    status = output(
        path,
        "--no-optional-locks",
        "status",
        "--porcelain",
        "--ignored=matching",
        "--untracked-files=all",
    )
    return (
        held(status)
        or nested_checkout_blocker(path, own=path)
        or checkout_change(path, branch=branch, head=local)
    )


def remove_worktree(
    repo: Path,
    *,
    path: Path,
    branch: str,
    local: str,
    dry_run: bool,
) -> str | None:
    if not is_directory(path):
        return "the worktree moved or disappeared"
    with gate_available(path, create=not dry_run) as available:
        if not available:
            return "a gate holds its lock"
        if blocker := cleanup_blocker(path, branch=branch, local=local):
            return blocker
        if not dry_run:
            _ = output(repo, "worktree", "remove", str(path))
        return None


def clean_local(
    repo: Path,
    *,
    branch: str,
    path: Path | None,
    target: str,
    dry_run: bool,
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
    repo: Path,
    *,
    branch: str,
    path: Path | None,
    local: str,
    dry_run: bool,
) -> bool:
    verb = "would remove" if dry_run else "removed"
    if path:
        if blocker := remove_worktree(
            repo, path=path, branch=branch, local=local, dry_run=dry_run
        ):
            say(f"kept {path}: {blocker}")
            return False
        say(f"{verb} worktree {path}")
    if not dry_run:
        _ = output(repo, "update-ref", "-d", f"refs/heads/{branch}", local)
    say(f"{verb} {branch} at {local[:9]}")
    return True


def clean_remote(
    repo: Path,
    *,
    branch: str,
    target: str,
    dry_run: bool,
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


def fast_forward(landing: Landing, *, target: Target) -> None:
    _ = output(landing.repo, "fetch", "-q", "origin")
    head = target.head
    if (
        clean_head(landing) != head
        or tip(landing.repo, ref=f"refs/remotes/origin/{landing.branch}")
        != head
    ):
        message = "landing branch moved during hosted verification"
        raise LandingError(message, 3)
    advance_main(landing.repo, target=target)


def advance_main(repo: Path, *, target: Target) -> None:
    require_base(repo, expected=target.base, head=target.head)
    pushed = git(
        str(repo),
        "push",
        "-q",
        f"--force-with-lease=refs/heads/main:{target.base}",
        "origin",
        f"{target.head}:refs/heads/main",
    )
    if pushed.returncode and "stale info" in pushed.stderr:
        message = "main moved during publication"
        raise LandingError(message, 3)
    _ = required(pushed)


def merge(
    landing: Landing,
    *,
    github: GitHub,
    head: str,
    expected: str,
    wait: Callable[[], None],
) -> None:
    body_file = landing.body
    if body_file is None:
        message = "no PR body for landing"
        raise LandingError(message)
    wait_for_base(landing, expected=expected, head=head, wait=wait)
    if clean_head(landing) != head:
        message = "landing head changed before publication"
        raise LandingError(message, 3)
    _ = output(
        landing.worktree,
        "push",
        "-q",
        "origin",
        f"{head}:refs/heads/{landing.branch}",
    )
    pr = open_pr(landing, github=github, body_file=body_file, wait=wait)
    say(f"#{pr} opened for {landing.branch}")
    target = Target(
        repository="JimLundin/sm-decomp",
        number=pr,
        branch=landing.branch,
        head=head,
        base=expected,
    )
    wait_for_ci(landing, github=github, target=target, wait=wait)
    fast_forward(landing, target=target)
    say(f"landed #{pr} at {head[:9]}")
    match comment := catching(LandingError)(github.comment)(
        pr, body=landed_comment(head)
    ):
        case Err():
            say(f"could not comment on #{pr}: {comment.error}")
        case _:
            pass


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
    revision = Revision(worktree=landing.worktree, base=base(landing))
    report_volume(revision, volume=volume)
    proof = checks(revision)
    head = prove(landing, commands=proof.commands)
    say(f"PREFLIGHT {head[:9]} {landing.branch}")
    match landing.body:
        case None:
            planned = f"push {landing.branch} at {head[:9]}"
            say(f"dry run: would {planned}, open its PR and land it")
            clean(landing, target=head, dry_run=True)
        case _:
            merge(
                landing,
                github=github,
                head=head,
                expected=revision.base,
                wait=wait,
            )
            clean(landing, target=head, dry_run=False)


def checks_in(revision: Revision, *, dry_run: bool) -> Proof:
    if not dry_run:
        return proving(None, revision.base)
    match standards(revision.worktree):
        case Path() as full:
            return proving(str(full), revision.base)
        case None:
            message = "no standards checkout to run the checks with"
            raise LandingError(message)


def wait_a_poll() -> None:
    sleep(POLL_SECONDS)


@final
@record
class Arguments:
    name: Annotated[str, Positional(text="the landing branch is land/NAME")]
    lanes: Annotated[
        FrozenList[str],
        Positional(
            metavar="lane", text="a reviewed branch on origin, in landing order"
        ),
    ]
    after: Annotated[
        str | None,
        Help(
            text="build on this landing head and publish only once it is on main"
        ),
    ] = None
    title: str | None = None
    body_file: Path | None = None
    mode: Annotated[
        Literal["land", "dry-run"],
        Flag(
            spelling="--dry-run",
            value="dry-run",
            text="run full local diagnostics with isolated source checks, without pushing or landing",
        ),
    ] = "land"


def run(arguments: OrderedSequence[str]) -> int:
    parser = standards_cli.arguments.build(
        Arguments,
        program="lane land",
        description="Land reviewed lanes on main.",
    )
    parsed = parser.parse(arguments)
    dry_run = parsed.mode == "dry-run"
    if not dry_run and not (parsed.title and parsed.body_file):
        parser.program.error(
            "--title and --body-file are required unless --dry-run"
        )
    directory = str(current_directory())
    common = git(
        directory,
        "rev-parse",
        "--path-format=absolute",
        "--git-common-dir",
    )
    repo = Path(required(common)).parent
    title = None if dry_run else parsed.title
    landing = Landing(
        repo=repo,
        name=parsed.name,
        lanes=parsed.lanes,
        after=parsed.after,
        title=title,
        body_file=parsed.body_file,
    )
    checking = partial(checks_in, dry_run=dry_run)
    match completed := catching(LandingError)(land)(
        landing,
        github=Gh(),
        checks=checking,
        wait=wait_a_poll,
        volume=engine_volume,
    ):
        case Err():
            _ = sys.stderr.write(f"{completed.error}\n")
            return completed.error.code
        case _:
            return 0
