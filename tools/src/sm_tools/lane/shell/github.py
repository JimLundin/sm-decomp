import shlex
from datetime import datetime
from typing import Annotated, Literal
lazy from collections.abc import Sequence

import msgspec
from ordered.types import FrozenList

from sm_tools.lane.core.land import JobTiming, RunListingError, WorkflowRun


class Blocker(msgspec.Struct, frozen=True):
    number: Annotated[int, msgspec.Meta(gt=0)]
    state: Literal["open", "closed"]
    html_url: Annotated[str, msgspec.Meta(pattern=r"^https://\S*$")]


def blockers(number: int, text: str) -> FrozenList[str]:
    pages = msgspec.json.decode(
        text, type=Annotated[list[list[Blocker]], msgspec.Meta(min_length=1)]
    )
    return FrozenList(
        f"#{number} is blocked by #{issue.number}. See it with `gh issue view {shlex.quote(issue.html_url)}`."
        for page in pages
        for issue in page
        if issue.state == "open"
    )


class Run(msgspec.Struct, frozen=True, rename="camel"):
    head_sha: str
    status: str
    conclusion: str
    event: str
    database_id: object = None
    attempt: object = None


def positive_int(value: object) -> int | None:
    return value if type(value) is int and value > 0 else None


def ci_run(text: str, head: str) -> WorkflowRun | None:
    try:
        runs = msgspec.json.decode(text, type=list[Run])
    except msgspec.DecodeError as error:
        message = f"gh run list: {error}"
        raise RunListingError(message) from error
    return next(
        (
            WorkflowRun(
                head,
                run.status,
                run.conclusion,
                run.event,
                positive_int(run.database_id),
                positive_int(run.attempt),
            )
            for run in runs
            if run.head_sha == head and run.event == "pull_request"
        ),
        None,
    )


class JobsPage(msgspec.Struct, frozen=True):
    jobs: Sequence[msgspec.Raw]


class Job(msgspec.Struct, frozen=True):
    name: str
    created_at: str
    started_at: str
    conclusion: object = None
    completed_at: str | None = None


def timestamp(value: str) -> datetime | None:
    try:
        stamp = datetime.fromisoformat(value)
    except ValueError:
        return None
    return stamp if stamp.tzinfo is not None else None


def job_timing(raw: msgspec.Raw) -> JobTiming | None:
    try:
        job = msgspec.json.decode(raw, type=Job)
    except msgspec.DecodeError:
        return None
    match timestamp(job.created_at), timestamp(job.started_at):
        case datetime() as created, datetime() as started if (
            job.conclusion != "skipped" and started >= created
        ):
            completed = (
                timestamp(job.completed_at)
                if job.completed_at is not None
                else None
            )
            return JobTiming(
                job.name,
                created,
                started,
                completed if completed and completed >= started else None,
            )
        case _:
            return None


def job_timings(text: str) -> FrozenList[JobTiming]:
    try:
        pages = msgspec.json.decode(text, type=list[JobsPage])
    except msgspec.DecodeError:
        return FrozenList()
    return FrozenList(
        timing
        for page in pages
        for raw in page.jobs
        if (timing := job_timing(raw)) is not None
    )
