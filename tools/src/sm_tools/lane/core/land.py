import json
from dataclasses import dataclass
from datetime import datetime
from pathlib import PurePath
from typing import TypeIs, cast
lazy from collections.abc import Sequence

from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

PR_TRIES = 6
POLL_SECONDS = 15
POLLS = 3 * 3600 // POLL_SECONDS
CACHES = FrozenOrderedSet((
    "__pycache__",
    ".mypy_cache",
    ".ruff_cache",
    ".venv",
    "uv.lock",
))
PENDING = "pending"
SUCCESS = "success"
HEAD_PREFIX = "branch refs/heads/"
WORKTREE_PREFIX = "worktree "
IGNORED = "!! "
RUN_FIELDS = "headSha,status,conclusion,event,databaseId,attempt"
RUST_CHECKS = "--checks=format,lint,test,workflows"
PREREVIEW = FrozenList((
    "uv",
    "run",
    "--locked",
    "--project",
    "tools",
    "prereview",
))
VOLUME = FrozenList(("uv", "run", "--locked", "--project", "tools", "volume"))
ENGINE_GROWTH = "Engine growth: "
NOTES = "refs/notes/checks"
NOTES_FETCHED = "refs/notes/origin/checks"
NOTES_UNION = "cat_sort_uniq"
NOTES_TRIES = 5
NOTES_BACKOFF_SECONDS = 1.0


class LandingError(Exception):
    def __init__(self, message: str, code: int = 1) -> None:
        super().__init__(message)
        self.code: int = code


class RunListingError(LandingError):
    pass


@dataclass(frozen=True, slots=True)
class WorkflowRun:
    head: str
    status: str
    conclusion: str
    event: str
    id: int | None = None
    attempt: int | None = None


def positive_int(value: object) -> int | None:
    return value if type(value) is int and value > 0 else None


def is_list(value: object) -> TypeIs[list[object]]:
    return isinstance(value, list)


def is_object(value: object) -> TypeIs[dict[object, object]]:
    return isinstance(value, dict)


def workflow_run(row: object) -> WorkflowRun:
    if is_object(row):
        match row:
            case {
                "headSha": str() as head,
                "status": str() as status,
                "conclusion": str() as conclusion,
                "event": str() as event,
            }:
                return WorkflowRun(
                    head,
                    status,
                    conclusion,
                    event,
                    positive_int(row.get("databaseId")),
                    positive_int(row.get("attempt")),
                )
            case _:
                pass
    message = f"gh run list printed a run without headSha, status, conclusion, event: {row!r}"
    raise RunListingError(message)


def workflow_runs(text: str) -> FrozenList[WorkflowRun]:
    try:
        decoded = cast("object", json.loads(text))
    except json.JSONDecodeError as error:
        message = f"gh run list printed no JSON: {error}"
        raise RunListingError(message) from error
    if not is_list(decoded):
        message = f"gh run list printed no list of runs: {text[:200]!r}"
        raise RunListingError(message)
    return FrozenList(workflow_run(row) for row in decoded)


def ci_run(runs: str, head: str) -> WorkflowRun | None:
    for run in workflow_runs(runs):
        if run.head == head and run.event == "pull_request":
            return run
    return None


@dataclass(frozen=True, slots=True)
class JobTiming:
    name: str
    created: datetime
    started: datetime
    completed: datetime | None

    @property
    def queued(self) -> float:
        return (self.started - self.created).total_seconds()


def timestamp(value: object) -> datetime | None:
    if not isinstance(value, str):
        return None
    try:
        stamp = datetime.fromisoformat(value)
    except ValueError:
        return None
    return stamp if stamp.tzinfo is not None else None


def job_timing(row: object) -> JobTiming | None:
    if not is_object(row) or row.get("conclusion") == "skipped":
        return None
    name = row.get("name")
    created = timestamp(row.get("created_at"))
    started = timestamp(row.get("started_at"))
    if (
        not isinstance(name, str)
        or created is None
        or started is None
        or started < created
    ):
        return None
    completed = timestamp(row.get("completed_at"))
    if completed is not None and completed < started:
        completed = None
    return JobTiming(name, created, started, completed)


def job_timings(text: str) -> FrozenList[JobTiming]:
    try:
        pages = cast("object", json.loads(text))
    except json.JSONDecodeError:
        return FrozenList()
    if not is_list(pages):
        return FrozenList()
    timings: list[JobTiming] = []
    for page in pages:
        rows = page.get("jobs") if is_object(page) else None
        if not is_list(rows):
            return FrozenList()
        timings.extend(
            timing for row in rows if (timing := job_timing(row)) is not None
        )
    return FrozenList(timings)


def queue_summary(jobs: Sequence[JobTiming]) -> str:
    if not jobs:
        return "job queue times unavailable"
    longest = max(jobs, key=lambda job: job.queued)
    detail = ", ".join(f"{job.name} {job.queued:g}s" for job in jobs)
    noun = "timed job" if len(jobs) == 1 else "timed jobs"
    summary = (
        f"{len(jobs)} {noun}, queue max {longest.queued:g}s ({longest.name})"
    )
    ends = [job.completed for job in jobs if job.completed is not None]
    if len(ends) == len(jobs):
        wall = max(ends) - min(job.created for job in jobs)
        summary += f", total wall {wall.total_seconds():g}s"
    return f"{summary}. Job queues: {detail}"


def held(status: str) -> str | None:
    lines = status.splitlines()
    if any(not line.startswith(IGNORED) for line in lines):
        return "it has uncommitted changes"
    ignored = FrozenList(
        line[3:]
        for line in lines
        if not line[3:].startswith("target/")
        and not CACHES & FrozenOrderedSet(line[3:].split("/"))
    )
    return (
        f"it has ignored files outside target/: {' '.join(ignored)}"
        if ignored
        else None
    )


def worktrees(listing: str) -> FrozenOrderedDict[str, PurePath]:
    found: dict[str, PurePath] = {}
    path = None
    for line in listing.splitlines():
        if line.startswith(WORKTREE_PREFIX):
            path = PurePath(line.removeprefix(WORKTREE_PREFIX))
        elif line.startswith(HEAD_PREFIX) and path:
            found[line.removeprefix(HEAD_PREFIX)] = path
    return FrozenOrderedDict(found)


def on(cherry: str) -> bool:
    return not any(line.startswith("+") for line in cherry.splitlines())


def conflict(
    commit: str, lane: str, files: Sequence[str], worktree: PurePath
) -> LandingError:
    return LandingError(
        f"CONFLICT {commit[:9]} from {lane}: {' '.join(files)}; resolve it in {worktree}, run git cherry-pick --continue, then run this again",
        2,
    )


def proving(standards: str, base: str) -> FrozenList[FrozenList[str]]:
    rust = (f"{standards}/rust/check.sh", "step")
    python = (f"{standards}/python/check.sh", "step")
    return FrozenList((
        FrozenList((*rust, RUST_CHECKS, ".")),
        FrozenList((*python, "tools")),
        FrozenList((*PREREVIEW, base)),
        FrozenList((*rust, "--verify", RUST_CHECKS, ".")),
        FrozenList((*python, "--verify", "tools")),
    ))


def failed_check(command: Sequence[str], status: int) -> str:
    return (
        f"{' '.join(command)} failed with status {status}; nothing was pushed"
    )


def notes_rejected(tries: int, reason: str) -> LandingError:
    return LandingError(
        f"origin rejected {NOTES} {tries} times, merging its notes before each retry: {reason}; run this again"
    )


def landed_comment(head: str) -> str:
    return (
        f"Landed on main as a fast-forward to `{head[:9]}`, its checks recorded"
        f" in `{NOTES}`."
    )


def justified(body: str) -> bool:
    return any(
        line.startswith(ENGINE_GROWTH)
        and line.removeprefix(ENGINE_GROWTH).strip()
        for line in body.splitlines()
    )


def growth_refused(
    grown: int | None, body: str, base: str
) -> LandingError | None:
    if grown is None:
        return LandingError(
            f"volume named no engine change since {base[:9]}; read its output above"
        )
    if grown <= 0 or justified(body):
        return None
    message = (
        f"the engine grows by {grown} code lines since {base[:9]}: add a line"
        f" '{ENGINE_GROWTH}<the feature or readability gain it buys>' to the body, then run this again"
    )
    return LandingError(message)


def growth_hint(grown: int | None) -> str | None:
    if grown is None or grown <= 0:
        return None
    return (
        f"dry run: the engine grows by {grown} code lines, so the body needs a line"
        f" '{ENGINE_GROWTH}<the feature or readability gain it buys>'"
    )
