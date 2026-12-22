from std.codec import Json

from sm_tools.core.lane.land import RunListingError, WorkflowRun
from sm_tools.shell.application.decoding import decoded


def ci_run(text: str, head: str) -> WorkflowRun | None:
    found = Json(tuple[WorkflowRun, ...]).parse(text)
    runs = decoded(found, "gh run list", refusal=RunListingError)
    return next(
        (
            run
            for run in runs
            if run.head == head and run.event == "pull_request"
        ),
        None,
    )
