import msgspec

from sm_tools.lane.core.land import RunListingError, WorkflowRun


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
