import sys
from argparse import ArgumentParser
from os import environ
from typing import Final
lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.replay_data import no_rom
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.engine_runner import Job, JobResult
from sm_tools.shell.application.io import is_file
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.ci.replay_data import check_cache
lazy from sm_tools.core.engine_runner import BuildRequest
lazy from sm_tools.shell.interfaces.run_context import execute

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


def content_job(root: Path, environment: OrderedMapping[str, str]) -> Job:
    def tests(
        _built: OrderedMapping[BuildRequest, Path],
        _scratch: Path,
    ) -> JobResult:
        done = output(*NEXTEST, cwd=root, env=environment, capture_stderr=False)
        return JobResult(outcome="failed" if done.returncode else "passed")

    return Job(name="nextest data import", builds=FrozenList(), run=tests)


def run(
    args: OrderedSequence[str],
    *,
    environment: OrderedMapping[str, str] | None = None,
) -> int:
    inherited = (
        environment
        if environment is not None
        else FrozenOrderedDict.of(environ)
    )
    parser = ArgumentParser(
        prog="run content",
        description="Run the content tests with pinned replay data.",
    )
    _ = parser.parse_args(args)
    cache = inherited.get("SM_CACHE")
    if status := check_cache(cache, ROOT):
        return status
    rom = ROOT / inherited.get("SM_ROM", "")
    if not is_file(rom):
        _ = sys.stderr.write(no_rom(str((ROOT / (cache or "")).parent)) + "\n")
        return 3
    receipt = execute(
        "content",
        jobs=FrozenList((content_job(ROOT, inherited),)),
        root=ROOT,
        environment=inherited,
    )
    return 0 if receipt.passed else 1
