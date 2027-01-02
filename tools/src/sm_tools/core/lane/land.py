from itertools import accumulate
from pathlib import PurePath
from typing import Final, final

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.steps import GUARDS, REQUIRED, TOOLS

PR_TRIES: Final = 6
POLL_SECONDS: Final = 15
POLLS: Final = 3 * 3600 // POLL_SECONDS
CACHES: Final = FrozenOrderedSet(
    "__pycache__",
    ".mypy_cache",
    ".ruff_cache",
    ".venv",
    "uv.lock",
)
HEAD_PREFIX: Final = "branch refs/heads/"
WORKTREE_PREFIX: Final = "worktree "
IGNORED: Final = "!! "
PREREVIEW: Final = FrozenList(
    "uv",
    "run",
    "--locked",
    "--project",
    "tools",
    "prereview",
)
VOLUME: Final = FrozenList(
    "uv",
    "run",
    "--locked",
    "--project",
    "tools",
    "volume",
)


class LandingError(Exception):
    def __init__(self, message: str, code: int = 1) -> None:
        super().__init__(message)
        self.code: int = code


class RunListingError(LandingError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def held(status: str) -> str | None:
    lines = status.splitlines()
    if any(not line.startswith(IGNORED) for line in lines):
        return "it has uncommitted changes"
    ignored = FrozenList.of(
        line[3:]
        for line in lines
        if not line[3:].startswith("target/")
        and not CACHES & FrozenOrderedSet.of(line[3:].split("/"))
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


def worktrees(listing: str) -> OrderedMapping[str, PurePath]:
    return FrozenOrderedDict.of_pairs(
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
    commit: str,
    *,
    lane: str,
    files: OrderedSequence[str],
    worktree: PurePath,
) -> LandingError:
    return LandingError(
        f"CONFLICT {commit[:9]} from {lane}: {' '.join(files)}; resolve it in {worktree}, run git cherry-pick --continue, then run this again",
        2,
    )


@final
@record
class Proof:
    commands: FrozenList[FrozenList[str]]


def proving(standards: str | None, base: str) -> Proof:
    local = FrozenList(
        FrozenList("git", "diff", "--check", base, "HEAD"),
        FrozenList(*PREREVIEW, base),
    )
    if standards is None:
        guards = FrozenList.of(
            FrozenList(*TOOLS, name, base) for name in GUARDS
        )
        return Proof(commands=FrozenList(*local, *guards))
    return Proof(
        commands=FrozenList(
            *local,
            FrozenList(*REQUIRED, standards),
            FrozenList(*TOOLS, "ci-steps", "checks", standards, "--isolated"),
        ),
    )


def failed_check(command: OrderedSequence[str], status: int) -> str:
    return f"{' '.join(command)} failed with status {status}; no landing branch was pushed"


def landed_comment(head: str) -> str:
    return f"Landed on main as a fast-forward to `{head}` after PR CI passed."
