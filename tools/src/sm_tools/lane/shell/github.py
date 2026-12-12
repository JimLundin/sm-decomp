from typing import TypedDict

import msgspec

from sm_tools.lane.core.land import RunListingError, WorkflowRun


class Run(TypedDict, closed=True):
    headSha: str
    status: str
    conclusion: str
    event: str


def ci_run(text: str, *, head: str) -> WorkflowRun | None:
    try:
        runs = msgspec.json.decode(text, type=list[Run])
    except msgspec.DecodeError as error:
        message = f"gh run list: {error}"
        raise RunListingError(message) from error
    return next(
        filter(None, (pull_request_run(run, head=head) for run in runs)), None
    )


def pull_request_run(run: Run, *, head: str) -> WorkflowRun | None:
    match run:
        case {
            "headSha": sha,
            "status": status,
            "conclusion": conclusion,
            "event": "pull_request" as event,
        } if sha == head:
            return WorkflowRun(
                head=head, status=status, conclusion=conclusion, event=event
            )
        case _:
            return None
