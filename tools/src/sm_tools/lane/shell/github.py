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
        filter(None, (pull_request_run(run, head=head) for run in runs)), None
    )


def pull_request_run(run: Run, *, head: str) -> WorkflowRun | None:
    if run.get("head_sha") != head or run.get("event") != "pull_request":
        return None
    return WorkflowRun(
        head=head,
        status=run.get("status"),
        conclusion=run.get("conclusion"),
        event=run.get("event"),
    )
