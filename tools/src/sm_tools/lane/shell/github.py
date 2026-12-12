import shlex
from typing import Annotated, Literal

import msgspec
from ordered.types import FrozenList

from sm_tools.lane.core.land import RunListingError, WorkflowRun


class Blocker(msgspec.Struct, frozen=True):
    number: Annotated[int, msgspec.Meta(gt=0)]
    state: Literal["open", "closed"]
    html_url: Annotated[str, msgspec.Meta(pattern=r"^https://\S*$")]


def blockers(number: int, text: str) -> FrozenList[str]:
    pages = msgspec.json.decode(
        text, type=Annotated[list[list[Blocker]], msgspec.Meta(min_length=1)]
    )
    return FrozenList(
        f"#{number} is blocked by #{issue.number}. See it with `gh issue view {shlex.quote(issue.html_url)}`."
        for page in pages
        for issue in page
        if issue.state == "open"
    )


class Run(msgspec.Struct, frozen=True, rename="camel"):
    head_sha: str
    status: str
    conclusion: str
    event: str


def ci_run(text: str, head: str) -> WorkflowRun | None:
    try:
        runs = msgspec.json.decode(text, type=list[Run])
    except msgspec.DecodeError as error:
        message = f"gh run list: {error}"
        raise RunListingError(message) from error
    return next(
        (
            WorkflowRun(head, run.status, run.conclusion, run.event)
            for run in runs
            if run.head_sha == head and run.event == "pull_request"
        ),
        None,
    )
