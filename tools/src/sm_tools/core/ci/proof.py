from pathlib import PurePosixPath
from re import fullmatch
from typing import Final, final

from std.collections import FrozenList
from std.record import record
lazy from std.collections import OrderedSequence

CI: Final = "ci.yml"
AUDIT: Final = "rust-audit.yml"
PENDING: Final = "pending"
SUCCESS: Final = "success"
FAILURE: Final = "failure"


@final
@record
class Target:
    repository: str
    head: str
    base: str
    number: int | None = None
    branch: str | None = None


@final
@record(unknown="ignore")
class Repository:
    id: int
    full_name: str


@final
@record(unknown="ignore")
class Pull:
    number: int


@final
@record(unknown="ignore")
class Run:
    id: int
    run_attempt: int
    event: str
    path: PurePosixPath
    repository: Repository
    head_repository: Repository
    head_branch: str
    head_sha: str
    display_title: str
    status: str
    conclusion: str | None
    pull_requests: FrozenList[Pull] | None = None


@final
@record(unknown="ignore")
class Job:
    run_id: int
    run_attempt: int
    head_sha: str
    name: str
    status: str
    conclusion: str | None


def linked(run: Run, target: Target) -> bool:
    title = fullmatch(
        r"PR #([1-9][0-9]*) on main at ([a-f0-9]{40})", run.display_title
    )
    if title is None or title[2] != target.base or not run.head_branch:
        return False
    if target.number is None:
        return target.branch is None
    return (
        title[1] == str(target.number)
        and run.head_branch == target.branch
        and (
            not run.pull_requests
            or any(pr.number == target.number for pr in run.pull_requests)
        )
    )


def trusted(run: Run, *, target: Target, workflow: str) -> bool:
    return (
        run.id > 0
        and run.run_attempt > 0
        and run.event == "pull_request"
        and run.path == PurePosixPath(".github/workflows") / workflow
        and run.head_sha == target.head
        and run.repository.id > 0
        and run.repository == run.head_repository
        and run.repository.full_name.casefold() == target.repository.casefold()
        and linked(run, target)
    )


def verdict(item: Run | Job) -> str:
    if item.status != "completed":
        return PENDING
    return SUCCESS if item.conclusion == SUCCESS else FAILURE


def job_result(jobs: OrderedSequence[Job], *, run: Run, name: str) -> str:
    matches = FrozenList.of(job for job in jobs if job.name == name)
    if len(matches) != 1:
        return FAILURE
    [job] = matches
    if (
        job.run_id != run.id
        or job.run_attempt != run.run_attempt
        or job.head_sha != run.head_sha
    ):
        return FAILURE
    return verdict(job)


def coverage(
    jobs: OrderedSequence[Job],
    *,
    run: Run,
    workflow: str,
    target: Target,
) -> str:
    if workflow == AUDIT:
        return job_result(jobs, run=run, name="rust-comparison")
    match target.number:
        case None:
            required = ("checks", "replay")
        case _:
            required = ("checks", "replay", "codebase-report / build")
    results = FrozenList.of(
        job_result(jobs, run=run, name=name) for name in required
    )
    if FAILURE in results:
        return FAILURE
    return PENDING if PENDING in results else SUCCESS
