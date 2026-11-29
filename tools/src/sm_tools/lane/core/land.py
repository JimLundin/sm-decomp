import datetime as dt
import json
import re
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, replace
from pathlib import PurePath
from typing import cast

from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.core.decoded import array, is_table, table
from sm_tools.ci.core.proof import PROOF_FILE, PROOF_REF, Proof

PR_TRIES = 6
POLL_SECONDS = 15
GATE_LINES = 20
GATE_ERRORS = 10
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
RUN_FIELDS = FrozenList(("headSha", "status", "conclusion", "event"))
FULL_GATE = FrozenList((
    "uv",
    "run",
    "--locked",
    "--project",
    "tools",
    "gate",
    "--full",
))
PROOF_LINE = re.compile(r"^PROOF (\S.*)$")
SKIPPED = "skipped"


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


def workflow_run(row: object) -> WorkflowRun:
    fields: Mapping[str, object] = (
        cast("Mapping[str, object]", row) if isinstance(row, Mapping) else {}
    )
    values = FrozenList(fields.get(name) for name in RUN_FIELDS)
    texts = FrozenList(value for value in values if isinstance(value, str))
    if len(texts) != len(RUN_FIELDS):
        message = f"gh run list printed a run without {', '.join(RUN_FIELDS)}: {row!r}"
        raise RunListingError(message)
    return WorkflowRun(*texts)


def workflow_runs(text: str) -> FrozenList[WorkflowRun]:
    try:
        decoded = cast("object", json.loads(text))
    except json.JSONDecodeError as error:
        message = f"gh run list printed no JSON: {error}"
        raise RunListingError(message) from error
    if not isinstance(decoded, list):
        message = f"gh run list printed no list of runs: {text[:200]!r}"
        raise RunListingError(message)
    return FrozenList(
        workflow_run(row) for row in cast("list[object]", decoded)
    )


def ci_state(runs: str, head: str) -> str:
    for run in workflow_runs(runs):
        if run.head == head and run.event == "pull_request":
            return run.conclusion if run.status == "completed" else PENDING
    return PENDING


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


@dataclass(frozen=True, slots=True)
class Gated:
    line: str
    proof: str


def gate_line(status: int, stdout: str, stderr: str) -> Gated:
    lines = stdout.strip().splitlines()
    if status != 0 or not lines or not lines[-1].startswith("GATE OK"):
        errors = stderr.strip().splitlines()[-GATE_ERRORS:]
        raise LandingError(
            "\n".join((
                f"the gate failed with status {status}:",
                *lines[-GATE_LINES:],
                *(("stderr:", *errors) if errors else ()),
            ))
        )
    found = PROOF_LINE.match(lines[-2]) if len(lines) > 1 else None
    if not found:
        message = "gate --full printed no PROOF line: commit everything and gate again"
        raise LandingError(message)
    return Gated(lines[-1], found.group(1))


def landing_proof(
    proof: Proof, *, head: str, tree: str, base: str, base_tree: str
) -> Proof:
    if proof.tree != tree or proof.base_tree != base_tree:
        message = (
            f"the gate's proof is of tree {proof.tree[:9]} over {proof.base_tree[:9]},"
            f" not the landing's {tree[:9]} over {base_tree[:9]}"
        )
        raise LandingError(message)
    return replace(proof, commit=head, base=base)


def proof_ref(head: str) -> str:
    return PROOF_REF.format(sha=head)


def proof_tree_line(blob: str) -> str:
    return f"100644 blob {blob}\t{PROOF_FILE}\n"


def when(text: object) -> dt.datetime | None:
    if not isinstance(text, str) or not text:
        return None
    try:
        return dt.datetime.fromisoformat(text)
    except ValueError:
        return None


def seconds(later: dt.datetime | None, earlier: dt.datetime | None) -> int:
    return round((later - earlier).total_seconds()) if later and earlier else 0


def queue_line(pr: int, run: int, listing: str) -> str:
    try:
        rows = array(table(cast("object", json.loads(listing))).get("jobs", []))
    except json.JSONDecodeError, TypeError:
        return f"#{pr} run {run}: no job listing"
    jobs = FrozenList(table(row) for row in rows if is_table(row))
    ran = FrozenList(job for job in jobs if job.get("conclusion") != SKIPPED)
    if not ran:
        return f"#{pr} run {run}: {len(jobs)} jobs, none ran"
    waits = FrozenList(
        (
            seconds(when(job.get("started_at")), when(job.get("created_at"))),
            str(job.get("name", "")),
        )
        for job in ran
    )
    longest = max(waits)
    created = FrozenList(
        stamp for job in jobs if (stamp := when(job.get("created_at")))
    )
    finished = FrozenList(
        stamp for job in jobs if (stamp := when(job.get("completed_at")))
    )
    wall = seconds(max(finished), min(created)) if created and finished else 0
    return (
        f"#{pr} run {run}: {len(ran)} of {len(jobs)} jobs ran,"
        f" queue max {longest[0]}s ({longest[1]}), total wall {wall}s"
    )


def landed_comment(head: str, proof: Proof) -> str:
    jobs = ", ".join(
        f"{name} {job.seconds}s" for name, job in proof.jobs.items()
    )
    return (
        f"Landed on main as a fast-forward to `{head[:9]}`; CI confirmed its"
        f" local proof (`{proof_ref(head)}`: {jobs or 'no jobs'}) and ran the"
        " jobs it lacks."
    )
