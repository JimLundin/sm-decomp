import re
from itertools import accumulate
from pathlib import PurePath
from re import MULTILINE
from typing import Final, final
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, Result

PR_TRIES: Final = 6
POLL_SECONDS: Final = 15
POLLS: Final = 3 * 3600 // POLL_SECONDS
CACHES: Final = FrozenOrderedSet((
    "__pycache__",
    ".mypy_cache",
    ".ruff_cache",
    ".venv",
    "uv.lock",
))
PENDING: Final = "pending"
SUCCESS: Final = "success"
HEAD_PREFIX: Final = "branch refs/heads/"
WORKTREE_PREFIX: Final = "worktree "
IGNORED: Final = "!! "
RUN_FIELDS: Final = "headSha,status,conclusion,event"
PREREVIEW: Final = FrozenList((
    "uv",
    "run",
    "--locked",
    "--project",
    "tools",
    "prereview",
))
VOLUME: Final = FrozenList((
    "uv",
    "run",
    "--locked",
    "--project",
    "tools",
    "volume",
))
MILESTONE: Final = "Milestone: "
START_LINE: Final = (
    "Engine at start: <revision> (<lines> lines). Closes only below that"
    " (MODEL §1 decision 38)."
)
ENGINE_AT_START: Final = re.compile(
    r"^Engine at start: (\S+) \((\d+) lines\)", MULTILINE
)


class LandingError(Exception):
    def __init__(self, message: str, code: int = 1) -> None:
        super().__init__(message)
        self.code: int = code


class RunListingError(LandingError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


@final
@record
class WorkflowRun:
    head: str
    status: str
    conclusion: str
    event: str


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


@final
@record
class Listed:
    line: str
    path: PurePath | None


def worktrees(listing: str) -> FrozenOrderedDict[str, PurePath]:
    return FrozenOrderedDict(
        (listed.line.removeprefix(HEAD_PREFIX), listed.path)
        for listed in accumulate(
            listing.splitlines(),
            latest_path,
            initial=Listed(line="", path=None),
        )
        if listed.line.startswith(HEAD_PREFIX) and listed.path is not None
    )


def latest_path(previous: Listed, line: str) -> Listed:
    if line.startswith(WORKTREE_PREFIX):
        return Listed(
            line=line, path=PurePath(line.removeprefix(WORKTREE_PREFIX))
        )
    return Listed(line=line, path=previous.path)


def on(cherry: str) -> bool:
    return not any(line.startswith("+") for line in cherry.splitlines())


def conflict(
    commit: str, *, lane: str, files: Sequence[str], worktree: PurePath
) -> LandingError:
    return LandingError(
        f"CONFLICT {commit[:9]} from {lane}: {' '.join(files)}; resolve it in {worktree}, run git cherry-pick --continue, then run this again",
        2,
    )


def checks(standards: str, *arguments: str) -> FrozenList[str]:
    return FrozenList((
        "uv",
        "run",
        "--frozen",
        "-q",
        "--all-packages",
        "--project",
        f"{standards}/checks",
        "python",
        "-I",
        "-m",
        "checks",
        *arguments,
    ))


@final
@record
class Proof:
    commands: Sequence[Sequence[str]]


def proving(standards: str, *, base: str) -> Proof:
    return Proof(
        commands=FrozenList((
            checks(standards, "run"),
            FrozenList((*PREREVIEW, base)),
            checks(standards, "verify"),
        ))
    )


def failed_check(command: Sequence[str], *, status: int) -> str:
    return f"{' '.join(command)} failed with status {status}; the landing branch was not pushed"


def landed_comment(notes: str, *, head: str) -> str:
    return (
        f"Landed on main as a fast-forward to `{head[:9]}`, its checks recorded"
        f" in `{notes}`."
    )


@final
@record
class Budget:
    milestone: int
    start: str
    lines: int


def milestone_lines(body: str) -> FrozenList[str]:
    return FrozenList(
        line.removeprefix(MILESTONE).strip()
        for line in body.splitlines()
        if line.startswith(MILESTONE)
    )


def named_milestone(body: str) -> Result[int | None, LandingError]:
    match milestone_lines(body):
        case ["none"]:
            return Ok(None)
        case [number] if number.isdigit():
            return Ok(int(number))
        case _:
            message = (
                f"the body needs one line '{MILESTONE}N', N the number of the milestone it"
                f" lands in, or '{MILESTONE}none' for a landing that leaves the engine alone"
            )
            return Err(LandingError(message))


def budget(milestone: int, *, description: str) -> Result[Budget, LandingError]:
    found = ENGINE_AT_START.search(description)
    if found is None:
        message = (
            f"milestone {milestone}'s description has no start line; add"
            f" '{START_LINE}' and run this again"
        )
        return Err(LandingError(message))
    return Ok(
        Budget(
            milestone=milestone, start=found.group(1), lines=int(found.group(2))
        )
    )


def standing(plan: Budget, *, running: int, own: int) -> str:
    return (
        f"milestone {plan.milestone}: engine {plan.lines} → {plan.lines + running}"
        f" since {plan.start[:9]}, running {running:+d}; this landing {own:+d}"
    )


def over_budget(plan: Budget, *, running: int, own: int) -> LandingError | None:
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
