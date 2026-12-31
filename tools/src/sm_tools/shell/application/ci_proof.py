from operator import attrgetter
from re import fullmatch
from typing import final
lazy from collections.abc import Callable

from std.collections import FrozenList
from std.record import record
from std.result import Err

from sm_tools.core.ci.proof import (
    AUDIT,
    CI,
    FAILURE,
    PENDING,
    SUCCESS,
    Job,
    Run,
    Target,
    coverage,
    trusted,
    verdict,
)
from sm_tools.shell.application.decoding import json_bytes


@final
@record(unknown="ignore")
class Runs:
    total_count: int
    workflow_runs: FrozenList[Run]


@final
@record(unknown="ignore")
class Jobs:
    total_count: int
    jobs: FrozenList[Job]


def qualify(
    read: Callable[[str], bytes],
    *,
    target: Target,
    workflow: str,
) -> str:
    if workflow not in {CI, AUDIT} or not fullmatch(
        r"[0-9a-f]{40}", target.head
    ):
        return FAILURE
    listing = (
        f"actions/workflows/{workflow}/runs?head_sha={target.head}"
        "&event=pull_request&per_page=100"
    )
    match first := json_bytes(read(listing), Runs):
        case Err():
            return FAILURE
        case _:
            pass
    runs = first.value.workflow_runs
    if len(runs) != first.value.total_count:
        return FAILURE
    run = max(runs, key=attrgetter("id"), default=None)
    if run is None:
        return PENDING
    if not trusted(run, target=target, workflow=workflow):
        return FAILURE
    return (
        confirmed(
            read, target=target, workflow=workflow, listing=listing, run=run
        )
        if verdict(run) == SUCCESS
        else verdict(run)
    )


def confirmed(
    read: Callable[[str], bytes],
    *,
    target: Target,
    workflow: str,
    listing: str,
    run: Run,
) -> str:
    path = f"actions/runs/{run.id}/attempts/{run.run_attempt}/jobs?per_page=100"
    match found := json_bytes(read(path), Jobs):
        case Err():
            return FAILURE
        case _:
            pass
    jobs = found.value.jobs
    if len(jobs) != found.value.total_count:
        return FAILURE
    result = coverage(jobs, run=run, workflow=workflow, target=target)
    if result != SUCCESS:
        return result
    match current := json_bytes(read(listing), Runs):
        case Err():
            return FAILURE
        case _:
            pass
    runs = current.value.workflow_runs
    if len(runs) != current.value.total_count:
        return FAILURE
    return (
        SUCCESS
        if max(runs, key=attrgetter("id"), default=None) == run
        else PENDING
    )
