import sys
from argparse import ArgumentParser
from os import environ
from typing import Final
lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import ReadableMapping, ReadableSequence

from sm_tools.ci.core.replay_data import no_rom
from sm_tools.ci.shell.replay_data import check_cache
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.engine_runner import Job, JobResult
from sm_tools.shell.process import output
lazy from sm_tools.core.engine_runner import BuildRequest
lazy from sm_tools.shell.run_context import execute

NEXTEST: Final = (
    "cargo",
    "nextest",
    "run",
    "--locked",
    "--no-fail-fast",
    "--run-ignored",
    "all",
    "--hide-progress-bar",
    "--failure-output",
    "never",
    "--success-output",
    "never",
    "-p",
    "data",
    "-p",
    "import",
)


def content_job(root: Path, environment: ReadableMapping[str, str]) -> Job:
    def tests(
        _built: ReadableMapping[BuildRequest, Path], _scratch: Path
    ) -> JobResult:
        done = output(
            *NEXTEST, cwd=str(root), env=environment, capture_stderr=False
        )
        return JobResult(outcome="failed" if done.returncode else "passed")

    return Job(name="nextest data import", builds=FrozenList(), run=tests)


def run(
    args: ReadableSequence[str],
    *,
    environment: ReadableMapping[str, str] = environ,
) -> int:
    parser = ArgumentParser(
        prog="run content",
        description="Run the content tests with pinned replay data.",
    )
    _ = parser.parse_args(args)
    settings = FrozenOrderedDict(environment.items())
    cache = settings.get("SM_CACHE")
    if status := check_cache(cache, ROOT):
        return status
    rom = ROOT / settings.get("SM_ROM", "")
    if not rom.is_file():
        _ = sys.stderr.write(no_rom(str((ROOT / (cache or "")).parent)) + "\n")
        return 3
    receipt = execute(
        "content",
        jobs=(content_job(ROOT, settings),),
        root=ROOT,
        environment=settings,
    )
    return 0 if receipt.passed else 1
