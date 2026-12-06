from dataclasses import dataclass
from itertools import accumulate
from pathlib import PurePath
lazy from collections.abc import Sequence
lazy from datetime import datetime

from ordered.types import FrozenList, FrozenOrderedDict, FrozenOrderedSet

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
RUST_CHECKS = "--checks=format,lint,test,workflows,doc-links"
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


class LandingError(Exception):
    def __init__(self, message: str, code: int = 1) -> None:
        super().__init__(message)
        self.code: int = code


class RunListingError(LandingError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


@dataclass(frozen=True, slots=True)
class WorkflowRun:
    head: str
    status: str
    conclusion: str
    event: str
    id: int | None = None
    attempt: int | None = None


@dataclass(frozen=True, slots=True)
class JobTiming:
    name: str
    created: datetime
    started: datetime
    completed: datetime | None

    @property
    def queued(self) -> float:
        return (self.started - self.created).total_seconds()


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
    lines = listing.splitlines()
    return FrozenOrderedDict(
        (line.removeprefix(HEAD_PREFIX), path)
        for line, path in zip(
            lines, accumulate(lines, latest_path, initial=None), strict=False
        )
        if line.startswith(HEAD_PREFIX) and path is not None
    )


def latest_path(path: PurePath | None, line: str) -> PurePath | None:
    if line.startswith(WORKTREE_PREFIX):
        return PurePath(line.removeprefix(WORKTREE_PREFIX))
    return path


def on(cherry: str) -> bool:
    return not any(line.startswith("+") for line in cherry.splitlines())


def conflict(
    commit: str, lane: str, files: Sequence[str], worktree: PurePath
) -> LandingError:
    return LandingError(
        f"CONFLICT {commit[:9]} from {lane}: {' '.join(files)}; resolve it in {worktree}, run git cherry-pick --continue, then run this again",
        2,
    )


def gate(standards: str, language: str, *rest: str) -> FrozenList[str]:
    return FrozenList((
        "uv",
        "run",
        "--frozen",
        "-q",
        "--project",
        f"{standards}/checks",
        "python",
        "-I",
        "-m",
        "checks",
        "gate",
        language,
        "step",
        *rest,
    ))


def gated(
    standards: str, base: str, *modes: str
) -> FrozenList[FrozenList[str]]:
    return FrozenList((
        gate(
            standards,
            "rust",
            *modes,
            RUST_CHECKS,
            f"--duplication-base={base}",
            ".",
        ),
        gate(standards, "python", *modes, "tools"),
    ))


def proving(standards: str, base: str) -> FrozenList[FrozenList[str]]:
    return FrozenList((
        *gated(standards, base),
        FrozenList((*PREREVIEW, base)),
        *gated(standards, base, "--verify"),
    ))


def failed_check(command: Sequence[str], status: int) -> str:
    return (
        f"{' '.join(command)} failed with status {status}; nothing was pushed"
    )


def notes_rejected(notes: str, tries: int, reason: str) -> LandingError:
    return LandingError(
        f"origin rejected {notes} {tries} times, merging its notes before each retry: {reason}; run this again"
    )


def landed_comment(notes: str, head: str) -> str:
    return (
        f"Landed on main as a fast-forward to `{head[:9]}`, its checks recorded"
        f" in `{notes}`."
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
