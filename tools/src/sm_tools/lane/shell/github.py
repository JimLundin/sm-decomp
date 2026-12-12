from dataclasses import dataclass
from functools import partial
lazy from collections.abc import Sequence

from pydantic import ConfigDict, with_config
from pydantic.alias_generators import to_camel
from std.decode import decoded_json
lazy from std.result import Result
lazy from std.schema import Malformed

from sm_tools.lane.core.land import UnreadableRuns, WorkflowRun


@with_config(ConfigDict(alias_generator=to_camel))
@dataclass(frozen=True, slots=True)
class Run:
    head_sha: str
    status: str
    conclusion: str
    event: str


def unreadable(malformed: Malformed) -> UnreadableRuns:
    return UnreadableRuns(message=malformed.at("gh run list").message)


def pull_request_run(runs: Sequence[Run], *, head: str) -> WorkflowRun | None:
    return next(
        (
            WorkflowRun(head, run.status, run.conclusion, run.event)
            for run in runs
            if run.head_sha == head and run.event == "pull_request"
        ),
        None,
    )


def ci_run(text: str, head: str) -> Result[WorkflowRun | None, UnreadableRuns]:
    found = decoded_json(text, schema=list[Run]).failing_as(unreadable)
    return found >> partial(pull_request_run, head=head)
