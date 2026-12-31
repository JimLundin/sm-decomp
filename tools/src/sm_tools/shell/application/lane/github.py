from typing import Final, final
lazy from collections.abc import Callable

from std.codec import Json
from std.collections import FrozenList
from std.record import record
from std.schema import camel, keyed

from sm_tools.core.ci.proof import AUDIT, CI, FAILURE, PENDING, SUCCESS, Target
from sm_tools.core.lane.land import RunListingError
from sm_tools.shell.application.ci_proof import qualify
from sm_tools.shell.application.decoding import decoded

REVIEW_QUERY: Final = """
query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      number state isDraft mergeable reviewDecision
      baseRefName baseRefOid baseRepository { nameWithOwner }
      headRefName headRefOid headRepository { nameWithOwner }
      reviewThreads(first: 100) {
        pageInfo { hasNextPage }
        nodes { isResolved }
      }
      latestReviews(first: 100) {
        pageInfo { hasNextPage }
        nodes { state commit { oid } }
      }
    }
  }
}
"""


@final
@keyed(camel)
@record
class Repository:
    name_with_owner: str


@final
@keyed(camel)
@record
class Page:
    has_next_page: bool


@final
@keyed(camel)
@record
class Thread:
    is_resolved: bool


@final
@record
class Commit:
    oid: str


@final
@record
class Review:
    state: str
    commit: Commit | None


@final
@keyed(camel)
@record
class Threads:
    page_info: Page
    nodes: FrozenList[Thread]


@final
@keyed(camel)
@record
class Reviews:
    page_info: Page
    nodes: FrozenList[Review]


@final
@keyed(camel)
@record
class PullRequest:
    number: int
    state: str
    is_draft: bool
    mergeable: str
    review_decision: str | None
    base_ref_name: str
    base_ref_oid: str
    base_repository: Repository
    head_ref_name: str
    head_ref_oid: str
    head_repository: Repository
    review_threads: Threads
    latest_reviews: Reviews


def pull_request(text: str) -> PullRequest:
    return decoded(
        Json(PullRequest).parse(text), "PR review", refusal=RunListingError
    )


def cleared(pr: PullRequest) -> bool:
    threads = pr.review_threads
    reviews = pr.latest_reviews
    if (
        threads.page_info.has_next_page
        or reviews.page_info.has_next_page
        or any(not thread.is_resolved for thread in threads.nodes)
        or any(review.state == "CHANGES_REQUESTED" for review in reviews.nodes)
    ):
        return False
    return pr.review_decision is None or approved(pr)


def approved(pr: PullRequest) -> bool:
    return pr.review_decision == "APPROVED" and any(
        review.state == "APPROVED"
        and review.commit is not None
        and review.commit.oid == pr.head_ref_oid
        for review in pr.latest_reviews.nodes
    )


def matches(pr: PullRequest, target: Target) -> bool:
    return (
        pr.state == "OPEN"
        and pr.number == target.number
        and pr.base_ref_name == "main"
        and pr.base_ref_oid == target.base
        and pr.head_ref_name == target.branch
    )


def readiness(pr: PullRequest, target: Target) -> str:
    if (
        not matches(pr, target)
        or pr.base_repository != pr.head_repository
        or pr.head_repository.name_with_owner != target.repository
        or pr.mergeable == "CONFLICTING"
    ):
        return FAILURE
    if (
        pr.is_draft
        or pr.head_ref_oid != target.head
        or pr.mergeable != "MERGEABLE"
        or not cleared(pr)
    ):
        return PENDING
    return SUCCESS


def acceptance(
    review: Callable[[], PullRequest],
    read: Callable[[str], bytes],
    *,
    target: Target,
) -> str:
    result = readiness(review(), target)
    if result != SUCCESS:
        return result
    for workflow in (CI, AUDIT):
        state = qualify(read, target=target, workflow=workflow)
        if state != SUCCESS:
            return state
    return readiness(review(), target)
