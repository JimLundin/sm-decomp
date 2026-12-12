import argparse
import os
import re
import subprocess
import sys
from pathlib import Path
lazy from collections.abc import Mapping, Sequence
lazy from typing import IO

from std.collections import FrozenList
from std.result import Err

from sm_tools.ci.core.replay_data import LOCK
from sm_tools.ci.core.witnesses import single_test, verdict_without_output
from sm_tools.core.engine_runner import BuildContext, BuildRequest, CargoTarget
from sm_tools.shell import run_context
from sm_tools.shell.engine_runner import Job, JobResult, workspace_packages
from sm_tools.shell.process import git
lazy from sm_tools.core.engine_runner import Receipt

TEST = "replay::played::tests::reviewed_runs_hold"
RANGE = re.compile(r"([^/\s]+)/([0-9]+)-([0-9]+)")
REQUIRED = ("SM_CACHE", "SM_ROM")


class Arguments(argparse.Namespace):
    diagnostic: bool = False
    selectors: Sequence[str] = ()


def output(
    command: Sequence[str], checkout: Path, environment: Mapping[str, str]
) -> tuple[int, str]:
    lines: list[str] = []
    with subprocess.Popen(
        command,
        cwd=checkout,
        env=environment,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        encoding="utf-8",
        errors="replace",
    ) as child:
        stdout: IO[str] | None = child.stdout
        for line in stdout or ():
            print(line, end="", flush=True)
            lines.append(line)
    return child.returncode, "".join(lines)


def workspace_package(root: Path, manifest: Path) -> str:
    match workspace_packages(root).get(manifest):
        case None:
            message = f"{manifest} is not a workspace package"
            raise ValueError(message)
        case package:
            return package


def artifact(paths: Mapping[BuildRequest, Path], request: BuildRequest) -> str:
    match paths.get(request):
        case None:
            message = f"no artifact for {request.target.name}"
            raise ValueError(message)
        case path:
            return str(path)


def reviewed_job(
    request: BuildRequest,
    verify: Path,
    selectors: Sequence[str],
    environment: Mapping[str, str],
) -> Job:
    test_environment = dict(environment) | {"SM_PLAYED": " ".join(selectors)}

    def reviewed(
        paths: Mapping[BuildRequest, Path], *, scratch: Path
    ) -> JobResult:
        _ = scratch
        status, text = output(
            (
                artifact(paths, request),
                *single_test(TEST, included="--ignored"),
                "--nocapture",
            ),
            verify,
            test_environment,
        )
        result = verdict_without_output(TEST, status=status, stdout=text)
        if isinstance(result, Err):
            print(
                f"played: {TEST} did not complete as the one test",
                file=sys.stderr,
            )
            return JobResult(outcome="incomplete")
        return JobResult(outcome="passed" if result.value.passed else "failed")

    return Job(name="reviewed", builds=FrozenList((request,)), run=reviewed)


def diagnostic_job(
    request: BuildRequest,
    root: Path,
    selector: str,
    environment: Mapping[str, str],
) -> Job:
    match = RANGE.fullmatch(selector)
    if match is None:
        message = "a diagnostic selector must be ROW/START-END"
        raise ValueError(message)
    row, start, end = match.groups()
    arguments = (
        "played",
        row,
        start,
        end,
        "--cache",
        environment.get("SM_CACHE", ""),
        "--rom",
        environment.get("SM_ROM", ""),
        "--lock",
        environment.get("SM_LOCK", ""),
    )

    def diagnostic(
        paths: Mapping[BuildRequest, Path], *, scratch: Path
    ) -> JobResult:
        _ = scratch
        status, _ = output(
            (artifact(paths, request), *arguments), root, environment
        )
        return JobResult(outcome="failed" if status else "passed")

    return Job(
        name=f"diagnostic {selector}",
        builds=FrozenList((request,)),
        run=diagnostic,
    )


def played_jobs(
    root: Path,
    selectors: Sequence[str],
    environment: Mapping[str, str],
    *,
    diagnostic: bool,
) -> FrozenList[Job]:
    verify = root / "crates/verify"
    package = workspace_package(root, verify)
    context = BuildContext(
        checkout=root,
        target_dir=root / (environment.get("CARGO_TARGET_DIR") or "target"),
        profile="verify",
    )
    if diagnostic:
        request = BuildRequest(
            context=context,
            target=CargoTarget(
                package_id=package, name="replay", kind="bin", test=False
            ),
        )
        return FrozenList(
            diagnostic_job(request, root, selector, environment)
            for selector in selectors
        )
    request = BuildRequest(
        context=context,
        target=CargoTarget(
            package_id=package, name="verify", kind="lib", test=True
        ),
    )
    return FrozenList((reviewed_job(request, verify, selectors, environment),))


def run(arguments: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(
        prog="run played",
        description="Compare played runs with their declarations or play explicit cuts.",
    )
    _ = parser.add_argument(
        "--diagnostic",
        action="store_true",
        help="play explicit ROW/START-END cuts without a reviewed claim",
    )
    _ = parser.add_argument("selectors", nargs="*", metavar="ROW[/START-END]")
    args = parser.parse_args(arguments, namespace=Arguments())
    if args.diagnostic and not explicit_cuts(args.selectors):
        parser.error(
            "--diagnostic requires one or more ROW/START-END selectors"
        )
    if missing := next(
        (name for name in REQUIRED if not os.environ.get(name)), None
    ):
        print(f"played: set {missing}", file=sys.stderr)
        return 2
    top = git(".", "rev-parse", "--show-toplevel")
    top.check_returncode()
    root = Path(top.stdout.strip())
    environment = os.environ | {
        "SM_LOCK": os.environ.get("SM_LOCK") or str(root / LOCK)
    }
    jobs = played_jobs(
        root, args.selectors, environment, diagnostic=args.diagnostic
    )
    mode = "diagnostic" if args.diagnostic else "reviewed"
    receipt = run_context.execute(
        "played",
        jobs=jobs,
        root=root,
        environment=environment,
        inputs={
            **run_context.installed_inputs(root, environment=environment),
            "mode": mode,
            "selectors": " ".join(args.selectors),
        },
    )
    return exit_status(receipt, diagnostic=args.diagnostic)


def explicit_cuts(selectors: Sequence[str]) -> bool:
    return bool(selectors) and all(RANGE.fullmatch(row) for row in selectors)


def exit_status(receipt: Receipt, *, diagnostic: bool) -> int:
    if receipt.passed:
        return 0
    if (
        not diagnostic
        and [job.outcome for job in receipt.jobs[:1]] == ["incomplete"]
        and all(result.outcome == "passed" for result in receipt.builds)
    ):
        return 4
    return 1 if diagnostic else 101
