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
        (
            WorkflowRun(
                head=head,
                status=run["status"],
                conclusion=run["conclusion"],
                event=run["event"],
            )
            for run in runs
            if run["headSha"] == head and run["event"] == "pull_request"
        ),
        None,
    )
