from typing import Annotated, TypedDict

from pydantic import Field
from std.decode import decoded_json
from std.schema import JsonValue

from sm_tools.lane.core.land import RunListingError, WorkflowRun
from sm_tools.shell.decoding import decoded


class Run(TypedDict, extra_items=JsonValue):
    head_sha: Annotated[str, Field(alias="headSha")]
    status: str
    conclusion: str
    event: str


def ci_run(text: str, head: str) -> WorkflowRun | None:
    found = decoded_json(text, tuple[Run, ...])
    runs = decoded(found, "gh run list", refusal=RunListingError)
    return next(
        (
            run
            for run in map(workflow_run, runs)
            if run.head == head and run.event == "pull_request"
        ),
        None,
    )


def workflow_run(run: Run) -> WorkflowRun:
    return WorkflowRun(
        head=run.get("head_sha"),
        status=run.get("status"),
        conclusion=run.get("conclusion"),
        event=run.get("event"),
    )
