import re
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
MILESTONE = "Milestone: "
START_LINE = (
    "Engine at start: <revision> (<lines> lines). Closes only below that"
    " (MODEL §1 decision 38)."
)
ENGINE_AT_START = re.compile(
    r"^Engine at start: (\S+) \((\d+) lines\)", re.MULTILINE
)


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


@dataclass(frozen=True, slots=True)
class Budget:
    milestone: int
    start: str
    lines: int


def named_milestone(body: str) -> int | None:
    named = FrozenList(
        line.removeprefix(MILESTONE).strip()
        for line in body.splitlines()
        if line.startswith(MILESTONE)
    )
    match named:
        case ["none"]:
            return None
        case [number] if number.isdigit():
            return int(number)
        case _:
            message = (
                f"the body needs one line '{MILESTONE}N', N the number of the milestone it"
                f" lands in, or '{MILESTONE}none' for a landing that leaves the engine alone"
            )
            raise LandingError(message)


def budget(milestone: int, description: str) -> Budget:
    found = ENGINE_AT_START.search(description)
    if found is None:
        message = (
            f"milestone {milestone}'s description has no start line; add"
            f" '{START_LINE}' and run this again"
        )
        raise LandingError(message)
    return Budget(milestone, found.group(1), int(found.group(2)))


def standing(plan: Budget, running: int, own: int) -> str:
    return (
        f"milestone {plan.milestone}: engine {plan.lines} → {plan.lines + running}"
        f" since {plan.start[:9]}, running {running:+d}; this landing {own:+d}"
    )


def over_budget(plan: Budget, running: int, own: int) -> LandingError | None:
    if running <= 0 or own <= 0:
        return None
    message = (
        f"milestone {plan.milestone} runs {running:+d} lines over its start and this"
        f" landing grows the engine by {own:+d}: land shrinking changes first"
    )
    return LandingError(message)


def unbudgeted(own: int) -> LandingError | None:
    if own == 0:
        return None
    message = (
        f"the engine changes by {own:+d} lines under '{MILESTONE}none'; name the"
        " milestone it lands in"
    )
    return LandingError(message)


def unmeasured(revision: str) -> LandingError:
    return LandingError(
        f"volume named no engine change since {revision[:9]}; read its output above"
    )
