from typing import Final

import pytest
from std.collections import FrozenList

from sm_tools.core.ci.proof import AUDIT, FAILURE, PENDING, SUCCESS
from sm_tools.core.lane.land import RunListingError
from sm_tools.shell.application.lane.github import (
    PullRequest,
    acceptance,
    pull_request,
    readiness,
)
from tests.ci.proof import BASE, FULL, HEAD, LAND, VALID, jobs, listing
from tests.samples import FIXTURES

OPEN: Final = f"""
{{
  "number": 21, "state": "OPEN", "isDraft": false, "mergeable": "MERGEABLE",
  "reviewDecision": null,
  "baseRefName": "main", "baseRefOid": "{BASE}",
  "baseRepository": {{"nameWithOwner": "repo/name"}},
  "headRefName": "lane", "headRefOid": "{HEAD}",
  "headRepository": {{"nameWithOwner": "repo/name"}},
  "reviewThreads": {{
    "pageInfo": {{"hasNextPage": false}}, "nodes": [{{"isResolved": true}}]
  }},
  "latestReviews": {{
    "pageInfo": {{"hasNextPage": false}}, "nodes": []
  }}
}}
"""
APPROVED: Final = OPEN.replace("null", '"APPROVED"').replace(
    "[]", f'[{{"state": "APPROVED", "commit": {{"oid": "{HEAD}"}}}}]'
)
AUDITED: Final = listing(workflow=AUDIT)


@pytest.mark.parametrize(
    ("body", "expected"),
    FrozenList((
        (OPEN, SUCCESS),
        (APPROVED, SUCCESS),
        (OPEN.replace("21", "22"), FAILURE),
        (OPEN.replace("OPEN", "CLOSED"), FAILURE),
        (OPEN.replace("MERGEABLE", "CONFLICTING"), FAILURE),
        (OPEN.replace('"main"', '"other"'), FAILURE),
        (OPEN.replace(BASE, HEAD), FAILURE),
        (OPEN.replace('"lane"', '"other"'), FAILURE),
        (OPEN.replace("repo/name", "fork/name", 1), FAILURE),
        (OPEN.replace("repo/name", "fork/name"), FAILURE),
        (OPEN.replace(HEAD, BASE), PENDING),
        (OPEN.replace("MERGEABLE", "UNKNOWN"), PENDING),
        (OPEN.replace('"isDraft": false', '"isDraft": true'), PENDING),
        (OPEN.replace('"isResolved": true', '"isResolved": false'), PENDING),
        (OPEN.replace('"hasNextPage": false', '"hasNextPage": true'), PENDING),
        (OPEN.replace("null", '"REVIEW_REQUIRED"'), PENDING),
        (OPEN.replace("null", '"CHANGES_REQUESTED"'), PENDING),
        (APPROVED.replace(f'"oid": "{HEAD}"', f'"oid": "{BASE}"'), PENDING),
        (APPROVED.replace("APPROVED", "CHANGES_REQUESTED"), PENDING),
    )),
)
def test_require_an_open_reviewed_pr_on_the_right_refs(
    body: str,
    expected: str,
) -> None:
    assert readiness(pull_request(body), LAND) == expected


@pytest.mark.parametrize(
    "body",
    FrozenList((
        "null",
        "{}",
        OPEN.replace('"isDraft": false,', ""),
        OPEN.replace('"isResolved": true', '"isResolved": null'),
    )),
)
def test_incomplete_pr_metadata_is_refused(body: str) -> None:
    with pytest.raises(RunListingError):
        _ = pull_request(body)


def test_rate_limit_page_is_refused_as_a_review() -> None:
    page = (FIXTURES / "rate-limited.html").read_text(encoding="utf-8")
    with pytest.raises(RunListingError):
        _ = pull_request(page)


@pytest.mark.parametrize(
    ("last", "audit", "expected"),
    FrozenList((
        (OPEN, jobs("rust-comparison"), SUCCESS),
        (OPEN, jobs("other"), FAILURE),
        (OPEN.replace(BASE, HEAD), jobs("rust-comparison"), FAILURE),
        (
            OPEN.replace("null", '"CHANGES_REQUESTED"'),
            jobs("rust-comparison"),
            PENDING,
        ),
    )),
)
def test_acceptance_rechecks_review_after_both_workflows(
    last: str,
    audit: bytes,
    expected: str,
) -> None:
    reviews = iter((OPEN, last))
    results = iter((VALID, FULL, VALID, AUDITED, audit, AUDITED))

    def review() -> PullRequest:
        return pull_request(next(reviews))

    def read(endpoint: str) -> bytes:
        assert endpoint.startswith("actions/")
        return next(results)

    assert acceptance(review, read, target=LAND) == expected
