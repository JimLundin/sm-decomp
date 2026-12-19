from hashlib import sha256
from re import fullmatch
from typing import Literal, NotRequired, TypedDict, final
lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record

from sm_tools.ci.core.replay_data import LOCK
from sm_tools.repository.shell.progress import read_admitted
from sm_tools.shell.repository_data import (
    Frame,
    OutcomeRow,
    ReplayLock,
    RepositoryDataError,
    RunOutcomeRow,
    decoded,
    read,
    run_outcome_of,
)
from sm_tools.shell.run_context import pinned_playback, source_identity
lazy from sm_tools.repository.core.data import Admitted, PlayedRun
lazy from sm_tools.repository.core.progress import Progress
lazy from sm_tools.shell.run_context import SourceIdentity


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
    example: Admitted | None = None


def detail_digest(
    job: PlayedJob, *, source: SourceIdentity, movie: str
) -> str | None:
    inputs = job["inputs"]
    if not job["passed"] or job["revision"] != source.revision:
        return None
    if (inputs.get("mode"), inputs.get("movie"), inputs.get("tree")) != (
        "reviewed",
        movie,
        source.tree,
    ) or not pinned_playback(inputs):
        return None
    if not job["build"] or any(
        row["outcome"] != "passed" for row in job["build"]
    ):
        return None
    match job["job"]:
        case (
            {"name": "reviewed", "outcome": "passed", "receipts": (digest,)},
        ):
            return digest if fullmatch(r"[0-9a-f]{64}", digest) else None
        case _:
            return None


def matches_run(report: ReviewedRun, run: PlayedRun) -> bool:
    return (report["row"], report["start"], report["end"]) == (
        run.row,
        run.start,
        run.end,
    )


def held_as_reviewed(report: ReviewedRun, run: PlayedRun) -> bool:
    return (
        report["verdict"] == "held"
        and "first_deviation" not in report
        and not report["seed_held"]
        and not report["unowned"]
        and (report["reviewed_held"], report["observed_held"])
        == (run.held, run.held)
        and run_outcome_of(report["reviewed_outcome"]) == run.outcome
        and report["reviewed_outcome"] == report["observed_outcome"]
    )


def power_on_locked(root: Path, run: PlayedRun, *, movie: str) -> bool:
    if (run.start, run.seed_frame, run.row.partition("-")[0]) != (0, 0, movie):
        return False
    lock = read(root / LOCK, schema=ReplayLock)
    starts = tuple(
        row["start"]
        for row in lock.get("row", FrozenList())
        if row["id"] == run.row
    )
    return starts == ("power-on",)


def credit(
    report: ReviewedRun, catalogue: FrozenList[Admitted], *, frames: int
) -> Credit | None:
    owners = FrozenOrderedDict(((row.kind, row.item), row) for row in catalogue)
    borrowed = report["borrowed"]
    if len(owners) != len(catalogue):
        return None
    if any(("borrowed", item) not in owners for item in borrowed) or any(
        ("masked", item) not in owners for item in report["masked"]
    ):
        return None
    if not borrowed:
        return Credit(alone=frames)
    return Credit(alone=0, example=owners["borrowed", borrowed[0]])


def read_evidence(
    path: Path, *, source: SourceIdentity, movie: str
) -> FrozenList[ReviewedRun]:
    digest = detail_digest(
        read(path, schema=PlayedJob), source=source, movie=movie
    )
    if digest is None:
        return FrozenList()
    detail = path.with_name(f"{path.name}.details") / f"{digest}.toml"
    data = detail.read_bytes()
    if sha256(data).hexdigest() != digest:
        return FrozenList()
    return decoded(detail, data=data, schema=PlayedDetail)["run"]


def read_credit(
    root: Path, progress: Progress, *, receipt: Path
) -> Credit | None:
    run = progress.selected
    if run is None or not receipt.is_file():
        return None
    source = source_identity(root)
    if source is None:
        return None
    try:
        reports = read_evidence(receipt, source=source, movie=progress.movie)
        if not reports or not power_on_locked(root, run, movie=progress.movie):
            return None
        match FrozenList(
            report for report in reports if matches_run(report, run)
        ):
            case (report,) if held_as_reviewed(report, run):
                return credit(
                    report,
                    read_admitted(root),
                    frames=min(run.held, progress.total),
                )
            case _:
                return None
    except OSError, RepositoryDataError:
        return None
