import argparse
import os
import sys
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

from std.collections import FrozenList

from sm_tools.ci.core.replay_data import no_rom
from sm_tools.ci.shell.replay_data import check_cache
from sm_tools.shell import process
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.engine_runner import Job, JobResult
lazy from sm_tools.core.engine_runner import BuildRequest
lazy from sm_tools.shell.run_context import execute

NEXTEST = (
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


def content_job(root: Path, environment: Mapping[str, str]) -> Job:
    def tests(_built: Mapping[BuildRequest, Path], _scratch: Path) -> JobResult:
        done = process.output(
            *NEXTEST, cwd=str(root), env=environment, capture_stderr=False
        )
        return JobResult("failed" if done.returncode else "passed")

    return Job("nextest data import", FrozenList(), tests)


def run(args: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(
        prog="run content",
        description="Run the content tests with pinned replay data.",
    )
    _ = parser.parse_args(args)
    environment = dict(os.environ)
    cache = environment.get("SM_CACHE")
    if status := check_cache(cache, ROOT):
        return status
    rom = ROOT / environment.get("SM_ROM", "")
    if not rom.is_file():
        print(no_rom(str((ROOT / (cache or "")).parent)), file=sys.stderr)
        return 3
    receipt = execute(
        "content",
        (content_job(ROOT, environment),),
        root=ROOT,
        environment=environment,
    )
    return 0 if receipt.passed else 1
