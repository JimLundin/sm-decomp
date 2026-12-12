import re
from dataclasses import dataclass
from itertools import accumulate
from pathlib import PurePath
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, Result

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
RUN_FIELDS = "headSha,status,conclusion,event"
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


@record
class Refused:
    message: str
    status: int = 1


@record
class UnreadableRuns:
    message: str


@dataclass(frozen=True, slots=True)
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
) -> Refused:
    return Refused(
        message=f"CONFLICT {commit[:9]} from {lane}: {' '.join(files)}; resolve it in {worktree}, run git cherry-pick --continue, then run this again",
        status=2,
    )


def checks(standards: str, *arguments: str) -> FrozenList[str]:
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
        *arguments,
    ))


def gate(standards: str, language: str, *rest: str) -> FrozenList[str]:
    return checks(standards, "gate", language, "step", *rest)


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


@dataclass(frozen=True, slots=True)
class Proof:
    commands: Sequence[Sequence[str]]
    push: Sequence[str]


def proving(standards: str, base: str) -> Proof:
    return Proof(
        FrozenList((
            *gated(standards, base),
            FrozenList((*PREREVIEW, base)),
            *gated(standards, base, "--verify"),
        )),
        checks(standards, "push-passes"),
    )


def failed_check(command: Sequence[str], status: int) -> str:
    return (
        f"{' '.join(command)} failed with status {status}; nothing was pushed"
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


def named_milestone(body: str) -> Result[int | None, Refused]:
    named = FrozenList(
        line.removeprefix(MILESTONE).strip()
        for line in body.splitlines()
        if line.startswith(MILESTONE)
    )
    match named:
        case ["none"]:
            return Ok(None)
        case [number] if number.isdigit():
            return Ok(int(number))
        case _:
            message = (
                f"the body needs one line '{MILESTONE}N', N the number of the milestone it"
                f" lands in, or '{MILESTONE}none' for a landing that leaves the engine alone"
            )
            return Err(Refused(message=message))


def budget(milestone: int, description: str) -> Result[Budget, Refused]:
    found = ENGINE_AT_START.search(description)
    if found is None:
        message = (
            f"milestone {milestone}'s description has no start line; add"
            f" '{START_LINE}' and run this again"
        )
        return Err(Refused(message=message))
    return Ok(Budget(milestone, found.group(1), int(found.group(2))))


def standing(plan: Budget, running: int, own: int) -> str:
    return (
        f"milestone {plan.milestone}: engine {plan.lines} → {plan.lines + running}"
        f" since {plan.start[:9]}, running {running:+d}; this landing {own:+d}"
    )


def over_budget(plan: Budget, running: int, own: int) -> Result[None, Refused]:
    if running <= 0 or own <= 0:
        return Ok(None)
    message = (
        f"milestone {plan.milestone} runs {running:+d} lines over its start and this"
        f" landing grows the engine by {own:+d}: land shrinking changes first"
    )
    return Err(Refused(message=message))


def unbudgeted(own: int) -> Result[None, Refused]:
    if own == 0:
        return Ok(None)
    message = (
        f"the engine changes by {own:+d} lines under '{MILESTONE}none'; name the"
        " milestone it lands in"
    )
    return Err(Refused(message=message))


def unmeasured(revision: str) -> Refused:
    return Refused(
        message=f"volume named no engine change since {revision[:9]}; read its output above"
    )
