from dataclasses import replace
from json import dumps
from typing import Final

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.proof import (
    AUDIT,
    CI,
    FAILURE,
    PENDING,
    SUCCESS,
    Target,
)
from sm_tools.core.ci.steps import reproduce
from sm_tools.shell.application.ci_proof import qualify

HEAD: Final = "a" * 40
BASE: Final = "b" * 40
LAND: Final = Target(
    repository="repo/name", head=HEAD, base=BASE, number=21, branch="lane"
)
MAIN: Final = replace(LAND, number=None, branch=None)
LIST: Final = f"actions/workflows/ci.yml/runs?head_sha={HEAD}&event=pull_request&per_page=100"
JOBS: Final = "actions/runs/57/attempts/2/jobs?per_page=100"


def listing(
    *,
    workflow: str = CI,
    source: str = "repo/name",
    base: str = BASE,
    number: int = 21,
    attempt: int = 2,
) -> bytes:
    return dumps(
        FrozenOrderedDict.of({
            "total_count": 1,
            "workflow_runs": (
                FrozenOrderedDict.of({
                    "id": 57,
                    "event": "pull_request",
                    "path": f".github/workflows/{workflow}",
                    "run_attempt": attempt,
                    "status": "completed",
                    "conclusion": SUCCESS,
                    "repository": FrozenOrderedDict.of({
                        "id": 1,
                        "full_name": "repo/name",
                    }),
                    "head_repository": FrozenOrderedDict.of({
                        "id": 1,
                        "full_name": source,
                    }),
                    "head_branch": "lane",
                    "head_sha": HEAD,
                    "display_title": f"PR #{number} on main at {base}",
                    "pull_requests": FrozenList[int](),
                }),
            ),
        }),
        default=dict,
    ).encode()


def jobs(*names: str) -> bytes:
    return dumps(
        FrozenOrderedDict.of({
            "total_count": len(names),
            "jobs": FrozenList(
                FrozenOrderedDict.of({
                    "name": name,
                    "status": "completed",
                    "conclusion": SUCCESS,
                    "run_id": 57,
                    "run_attempt": 2,
                    "head_sha": HEAD,
                })
                for name in names
            ),
        }),
        default=dict,
    ).encode()


VALID: Final = listing()
REPORT: Final = "codebase-report / build"
FULL: Final = jobs("checks", "replay", REPORT)


def proof(
    *,
    runs: bytes = VALID,
    batch: bytes = FULL,
    current: bytes | None = None,
    target: Target = LAND,
    workflow: str = CI,
) -> str:
    replies = iter((runs, batch, current if current is not None else runs))
    paths = iter((LIST, JOBS, LIST))

    def read(endpoint: str) -> bytes:
        assert endpoint == next(paths).replace(CI, workflow)
        return next(replies)

    return qualify(read, target=target, workflow=workflow)


@pytest.mark.parametrize(
    ("batch", "expected"),
    FrozenList((
        (FULL, SUCCESS),
        (jobs("checks", "replay"), FAILURE),
        (jobs("checks", REPORT), FAILURE),
        (jobs("fork-source", REPORT), FAILURE),
        (jobs("target"), FAILURE),
        (jobs("checks", "replay", "replay", REPORT), FAILURE),
        (FULL.replace(b'"total_count": 3', b'"total_count": 4'), FAILURE),
        (FULL.replace(b'"run_id": 57', b'"run_id": 52'), FAILURE),
        (FULL.replace(b'"run_attempt": 2', b'"run_attempt": 1'), FAILURE),
        (FULL.replace(HEAD.encode(), b"earlier"), FAILURE),
        (FULL.replace(b'"success"', b'"skipped"'), FAILURE),
        (FULL.replace(b'"success"', b'"cancelled"'), FAILURE),
        (FULL.replace(b'"success"', b'"failure"'), FAILURE),
        (FULL.replace(b'"completed"', b'"in_progress"'), PENDING),
        (b"{}", FAILURE),
    )),
)
def test_every_landing_job_must_pass_in_one_attempt(
    batch: bytes, expected: str
) -> None:
    assert proof(batch=batch) == expected


@pytest.mark.parametrize(
    "runs",
    FrozenList((
        VALID.replace(b"pull_request", b"push"),
        VALID.replace(b"pull_request", b"workflow_dispatch"),
        listing(workflow=AUDIT),
        listing(source="fork/name"),
        listing(base="earlier"),
        listing(number=42),
        listing(attempt=0),
        VALID.replace(b"success", b"cancelled"),
        VALID.replace(b"success", b"failure"),
        VALID.replace(b"on main at", b"on other at"),
        VALID.replace(b'"head_branch": "lane"', b'"head_branch": "else"'),
        VALID.replace(HEAD.encode(), b"earlier"),
        VALID.replace(b'"total_count": 1', b'"total_count": 2'),
        VALID.replace(b"PR #21", b"previous user title"),
        VALID.replace(
            b'"pull_requests": []', b'"pull_requests": [{"number": 19}]'
        ),
        VALID.replace(b'"display_title"', b'"old_title"'),
        VALID.replace(
            b'"head_repository": {"id": 1', b'"head_repository": {"id": 4'
        ),
        b"1",
        b"bad",
    )),
)
def test_green_jobs_cannot_replace_trusted_identity(runs: bytes) -> None:
    assert proof(runs=runs) == FAILURE


def test_current_attempt_cannot_change_during_job_lookup() -> None:
    assert proof(current=listing(attempt=3)) == PENDING
    assert proof(current=b"") == FAILURE
    assert proof(runs=b'{"total_count":0,"workflow_runs":[]}') == PENDING


def test_newer_run_supersedes_a_successful_run() -> None:
    pending = VALID.replace(b"completed", b"in_progress").replace(
        b'"success"', b"null"
    )
    previous = VALID.partition(b"[")[2][:-2].replace(b'"id": 57', b'"id": 49')
    both = pending.replace(b'"total_count": 1', b'"total_count": 2').replace(
        b'"workflow_runs": [', b'"workflow_runs": [' + previous + b","
    )
    assert proof(runs=both) == PENDING


def test_main_reuses_both_required_jobs_and_landing_also_needs_report() -> None:
    assert proof(batch=jobs("checks", "replay"), target=MAIN) == SUCCESS
    assert (
        proof(
            runs=VALID.replace(
                b'"pull_requests": []', b'"pull_requests": null'
            ),
            target=MAIN,
        )
        == SUCCESS
    )
    assert (
        proof(runs=VALID.replace(b"PR #21", b"older"), target=MAIN) == FAILURE
    )
    assert proof(batch=jobs("checks"), target=MAIN) == FAILURE
    assert proof(batch=jobs("replay"), target=MAIN) == FAILURE
    assert proof(runs=listing(source="fork/name"), target=MAIN) == FAILURE
    assert proof(runs=listing(base="else"), target=MAIN) == FAILURE


def test_comparison_is_evidence_only_from_its_own_workflow() -> None:
    runs = listing(workflow=AUDIT)
    batch = jobs("rust-comparison")
    assert proof(workflow=AUDIT, runs=runs, batch=batch) == SUCCESS
    assert proof(workflow=AUDIT, runs=runs, batch=FULL) == FAILURE
    assert proof(batch=batch) == FAILURE


def test_latest_completed_partial_retry_does_not_borrow_earlier_jobs() -> None:
    assert proof(batch=jobs("replay")) == FAILURE
    assert proof(batch=jobs("checks", REPORT)) == FAILURE


def test_retry_guidance_rebuilds_the_whole_attempt() -> None:
    assert reproduce(HEAD, "77").endswith("gh run rerun 77.")
