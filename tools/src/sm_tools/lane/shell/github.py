from dataclasses import dataclass

from pydantic import ConfigDict, with_config
from pydantic.alias_generators import to_camel
from std.decode import decoded_json

from sm_tools.lane.core.land import RunListingError, WorkflowRun
from sm_tools.shell.decoding import decoded


@with_config(ConfigDict(alias_generator=to_camel))
@dataclass(frozen=True, slots=True)
class Run:
    head_sha: str
    status: str
    conclusion: str
    event: str


def ci_run(text: str, head: str) -> WorkflowRun | None:
    found = decoded_json(text, schema=list[Run])
    runs = decoded(found, "gh run list", RunListingError)
    return next(
        (
            WorkflowRun(head, run.status, run.conclusion, run.event)
            for run in runs
            if run.head_sha == head and run.event == "pull_request"
        ),
        None,
    )
