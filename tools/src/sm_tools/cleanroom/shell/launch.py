from dataclasses import dataclass
lazy from collections.abc import Callable
lazy from pathlib import Path

import msgspec
from std.collections import FrozenList

from sm_tools.cleanroom.core.export import Export, lane_name
from sm_tools.cleanroom.core.launch import ResultEvent, report
from sm_tools.cleanroom.core.lexicon import lines
from sm_tools.cleanroom.shell import run
from sm_tools.cleanroom.shell.export import write
from sm_tools.cleanroom.shell.lane import CleanroomError, Lane

type Done = tuple[str, bool]


class ResultWire(msgspec.Struct, frozen=True, rename={"kind": "type"}):
    kind: str
    result: str | None = None
    total_cost_usd: float | None = None
    duration_ms: int | None = None
    num_turns: int | None = None
    is_error: bool | None = None


@dataclass(frozen=True, slots=True)
class Steps:
    export: Callable[[Export, Path], str]
    probe: Callable[[str], Done]
    run: Callable[[str], Done]


CONFINED = Steps(write, run.probe, run.run)


def event(line: str) -> ResultEvent | None:
    try:
        found = msgspec.json.decode(line, type=ResultWire)
    except msgspec.DecodeError:
        return None
    return (
        ResultEvent(
            found.result,
            found.total_cost_usd,
            found.duration_ms,
            found.num_turns,
            found.is_error,
        )
        if found.kind == "result"
        else None
    )


def last_result(transcript: str) -> ResultEvent | None:
    found = (
        event(line)
        for line in reversed(FrozenList(lines(transcript)))
        if '"result"' in line
    )
    return next((item for item in found if item is not None), None)


def session_report(transcript: str, scans: str) -> str:
    return report(last_result(transcript), scans)


def stopped(out: str, name: str, step: str, said: str) -> Done:
    return f"{out}{said}\nLAUNCH STOPPED {name} at the {step}\n", True


def attempt(step: Callable[[str], Done], name: str) -> Done:
    try:
        said, failed = step(name)
    except CleanroomError as error:
        return str(error), True
    return (said.rstrip(), True) if failed else (said, False)


def read_or_empty(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except OSError:
        return ""


def launch_with(steps: Steps, export: Export, brief: Path, lane: Path) -> Done:
    name = lane_name(export.domain, export.role)
    try:
        out = steps.export(export, brief)
    except CleanroomError as error:
        return stopped("", name, "export", str(error))
    for step, done in (("probe", steps.probe), ("run", steps.run)):
        said, failed = attempt(done, name)
        if failed:
            return stopped(out, name, step, said)
        out += said
    lane_report = session_report(
        read_or_empty(lane / "transcript.jsonl"),
        read_or_empty(lane / "scan.log"),
    )
    return (
        f"{out}{lane_report}LAUNCH OK {name}: read the report, then import or send it back\n",
        False,
    )


def launch(export: Export, brief: Path) -> Done:
    name = lane_name(export.domain, export.role)
    return launch_with(CONFINED, export, brief, Lane.of(name).dir)
