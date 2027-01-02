from hashlib import sha256
from re import fullmatch
from typing import Final, Literal, NotRequired, TypedDict, final
lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Ok, catching
lazy from std.collections import OrderedSequence

from sm_tools.core.ci.replay_data import LOCK
from sm_tools.core.repository.data import RepositoryDataError
from sm_tools.shell.application.io import read_bytes
from sm_tools.shell.application.repository.progress import (
    MOVIE_PROGRESS,
    read_admitted,
)
from sm_tools.shell.application.repository_data import (
    Frame,
    OutcomeRow,
    ReplayLock,
    RunOutcomeRow,
    decoded,
    read,
    run_outcome_of,
)
from sm_tools.shell.interfaces.git import git
from sm_tools.shell.interfaces.run_context import (
    pinned_playback,
    source_identity,
)
lazy from sm_tools.core.repository.data import Admitted, PlayedRun
lazy from sm_tools.core.repository.progress import Progress
lazy from sm_tools.shell.interfaces.run_context import SourceIdentity

REVIEWED_FILES: Final = (LOCK, MOVIE_PROGRESS)


class JobRow(TypedDict, closed=True):
    name: str
    outcome: str
    receipts: FrozenList[str]


class PlayedJob(TypedDict, closed=True):
    revision: str
    selection: Literal["played"]
    passed: bool
    inputs: FrozenOrderedDict[str, str]
    build: FrozenList[JobRow]
    job: tuple[JobRow]


class ReviewedRun(TypedDict, closed=True):
    row: str
    start: Frame
    end: Frame
    reviewed_held: Frame
    observed_held: Frame
    reviewed_outcome: RunOutcomeRow
    observed_outcome: OutcomeRow
    first_deviation: NotRequired[Frame]
    seed_held: FrozenList[str]
    unowned: FrozenList[str]
    borrowed: FrozenList[str]
    masked: FrozenList[str]
    verdict: Literal["held", "deviated"]


class PlayedDetail(TypedDict, closed=True):
    format: Literal[1]
    run: FrozenList[ReviewedRun]


@final
@record
class Credit:
    alone: int
    borrowed: FrozenList[Admitted]
    masked: FrozenList[str]


def reviewed_files(root: Path, *, source: SourceIdentity) -> bool:
    listed = git(str(root), "ls-tree", source.tree, "--", *REVIEWED_FILES)
    paths = listed.stdout.splitlines()
    return (
        listed.returncode == 0
        and len(paths) == len(REVIEWED_FILES)
        and all(
            row.startswith(("100644 blob ", "100755 blob ")) for row in paths
        )
    )


def detail_digest(
    job: PlayedJob,
    *,
    source: SourceIdentity,
    movie: str,
) -> str | None:
    inputs = job.get("inputs")
    bound = (
        job.get("passed")
        and job.get("revision") == source.revision
        and inputs.get("mode") == "reviewed"
        and inputs.get("movie") == movie
        and inputs.get("tree") == source.tree
        and pinned_playback(inputs)
    )
    if (
        not bound
        or not job.get("build")
        or any(row.get("outcome") != "passed" for row in job.get("build"))
    ):
        return None
    match job.get("job"):
        case (
            {"name": "reviewed", "outcome": "passed", "receipts": (digest,)},
        ):
            return digest if fullmatch(r"[0-9a-f]{64}", digest) else None
        case _:
            return None


def matches_run(report: ReviewedRun, run: PlayedRun) -> bool:
    return (report.get("row"), report.get("start"), report.get("end")) == (
        run.row,
        run.start,
        run.end,
    )


def held_as_reviewed(report: ReviewedRun, run: PlayedRun) -> bool:
    return (
        report.get("verdict") == "held"
        and "first_deviation" not in report
        and not report.get("seed_held")
        and not report.get("unowned")
        and (report.get("reviewed_held"), report.get("observed_held"))
        == (run.held, run.held)
        and run_outcome_of(report.get("reviewed_outcome")) == run.outcome
        and report.get("reviewed_outcome") == report.get("observed_outcome")
    )


def power_on_locked(root: Path, run: PlayedRun, *, movie: str) -> bool:
    prefix, _, _ = run.row.partition("-")
    if (run.start, run.seed_frame, prefix) != (0, 0, movie):
        return False
    lock = read(root / LOCK, schema=ReplayLock)
    starts = FrozenList.of(
        row.get("start")
        for row in lock.get("row", FrozenList())
        if row.get("id") == run.row
    )
    return starts == ("power-on",)


def credit(
    report: ReviewedRun,
    catalogue: OrderedSequence[Admitted],
    *,
    frames: int,
) -> Credit | None:
    owners = FrozenOrderedDict.of_pairs(
        ((row.kind, row.item), row) for row in catalogue
    )
    borrowed = report.get("borrowed")
    if len(owners) != len(catalogue) or any(
        (kind, item) not in owners
        for kind, entries in (
            ("borrowed", borrowed),
            ("masked", report.get("masked")),
        )
        for item in entries
    ):
        return None
    return Credit(
        alone=0 if borrowed else frames,
        borrowed=FrozenList.of(
            owner
            for item in borrowed
            if (owner := owners.get(("borrowed", item))) is not None
        ),
        masked=report.get("masked"),
    )


def read_evidence(path: Path, *, digest: str) -> FrozenList[ReviewedRun]:
    detail = path.with_name(f"{path.name}.details") / f"{digest}.toml"
    data = read_bytes(detail)
    if sha256(data).hexdigest() != digest:
        return FrozenList()
    return decoded(detail, data=data, schema=PlayedDetail).get("run")


def matched_report(
    receipt: Path,
    *,
    source: SourceIdentity,
    run: PlayedRun,
    movie: str,
) -> ReviewedRun | None:
    job = read(receipt, schema=PlayedJob)
    digest = detail_digest(job, source=source, movie=movie)
    if digest is None:
        return None
    reports = read_evidence(receipt, digest=digest)
    match FrozenList.of(
        report for report in reports if matches_run(report, run)
    ):
        case (report,) if held_as_reviewed(report, run):
            return report
        case _:
            return None


@catching(OSError, RepositoryDataError, UnicodeError)
def reviewed_credit(
    root: Path,
    run: PlayedRun,
    *,
    movie: str,
    frames: int,
    receipt: Path,
) -> Credit | None:
    source = source_identity(root)
    if (
        source is None
        or not reviewed_files(root, source=source)
        or not power_on_locked(root, run, movie=movie)
    ):
        return None
    report = matched_report(receipt, source=source, run=run, movie=movie)
    if report is None:
        return None
    proof = credit(report, read_admitted(root), frames=frames)
    return proof if source_identity(root) == source else None


def read_credit(
    root: Path,
    progress: Progress,
    *,
    receipt: Path,
) -> Credit | None:
    run = progress.selected
    if run is None:
        return None
    proof = reviewed_credit(
        root,
        run,
        movie=progress.movie,
        frames=min(run.held, progress.total),
        receipt=receipt,
    )
    return proof.value if isinstance(proof, Ok) else None
