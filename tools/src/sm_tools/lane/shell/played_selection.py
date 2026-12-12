import os
import re
import sys
from argparse import ArgumentParser
from pathlib import Path
from subprocess import PIPE, STDOUT, Popen
from typing import Final, final
lazy from collections.abc import Iterable, Iterator, Mapping, Sequence
lazy from typing import IO

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.replay_data import LOCK
from sm_tools.ci.core.witnesses import single_test, verdict_without_output
from sm_tools.core.engine_runner import BuildContext, BuildRequest, CargoTarget
from sm_tools.shell import run_context
from sm_tools.shell.engine_runner import Job, JobResult, workspace_packages
from sm_tools.shell.process import git
lazy from sm_tools.core.engine_runner import Receipt

TEST: Final = "replay::played::tests::reviewed_runs_hold"
RANGE: Final = re.compile(r"([^/\s]+)/([0-9]+)-([0-9]+)")
REQUIRED: Final = ("SM_CACHE", "SM_ROM")


@final
class Arguments:
    diagnostic: bool = False
    selectors: Sequence[str] = ()


def echoed(lines: Iterable[str]) -> Iterator[str]:
    for line in lines:
        _ = sys.stdout.write(line)
        _ = sys.stdout.flush()
        yield line


def output(
    command: Sequence[str], *, checkout: Path, environment: Mapping[str, str]
) -> tuple[int, str]:
    with Popen(
        command,
        cwd=checkout,
        env=environment,
        stdout=PIPE,
        stderr=STDOUT,
        encoding="utf-8",
        errors="replace",
    ) as child:
        stdout: IO[str] | None = child.stdout
        text = "".join(echoed(stdout or ()))
    return child.returncode, text


def workspace_package(root: Path, *, manifest: Path) -> str:
    match workspace_packages(root).get(manifest):
        case None:
            message = f"{manifest} is not a workspace package"
            raise ValueError(message)
        case package:
            return package


def artifact(
    paths: Mapping[BuildRequest, Path], *, request: BuildRequest
) -> str:
    match paths.get(request):
        case None:
            message = f"no artifact for {request.target.name}"
            raise ValueError(message)
        case path:
            return str(path)


def reviewed_job(
    request: BuildRequest,
    *,
    verify: Path,
    selectors: Sequence[str],
    environment: Mapping[str, str],
) -> Job:
    test_environment = FrozenOrderedDict({
        **environment,
        "SM_PLAYED": " ".join(selectors),
    })

    def reviewed(paths: Mapping[BuildRequest, Path]) -> JobResult:
        status, text = output(
            (
                artifact(paths, request=request),
                *single_test(TEST, "--ignored"),
                "--nocapture",
            ),
            checkout=verify,
            environment=test_environment,
        )
        try:
            result = verdict_without_output(TEST, status, text)
        except ValueError:
            _ = sys.stderr.write(
                f"played: {TEST} did not complete as the one test\n"
            )
            return JobResult("incomplete")
        return JobResult("passed" if result.passed else "failed")

    return Job(
        "reviewed",
        FrozenList((request,)),
        lambda paths, _scratch: reviewed(paths),
    )


def diagnostic_job(
    request: BuildRequest,
    *,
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

    def diagnostic(paths: Mapping[BuildRequest, Path]) -> JobResult:
        status, _ = output(
            (artifact(paths, request=request), *arguments),
            checkout=root,
            environment=environment,
        )
        return JobResult("failed" if status else "passed")

    return Job(
        f"diagnostic {selector}",
        FrozenList((request,)),
        lambda paths, _scratch: diagnostic(paths),
    )


def played_jobs(
    root: Path,
    *,
    selectors: Sequence[str],
    environment: Mapping[str, str],
    diagnostic: bool,
) -> FrozenList[Job]:
    verify = root / "crates/verify"
    package = workspace_package(root, manifest=verify)
    context = BuildContext(
        root, root / (environment.get("CARGO_TARGET_DIR") or "target"), "verify"
    )
    if diagnostic:
        request = BuildRequest(
            context, CargoTarget(package, "replay", "bin", test=False)
        )
        return FrozenList(
            diagnostic_job(
                request, root=root, selector=selector, environment=environment
            )
            for selector in selectors
        )
    request = BuildRequest(
        context, CargoTarget(package, "verify", "lib", test=True)
    )
    return FrozenList((
        reviewed_job(
            request, verify=verify, selectors=selectors, environment=environment
        ),
    ))


def run(arguments: Sequence[str]) -> int:
    parser = ArgumentParser(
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
        _ = sys.stderr.write(f"played: set {missing}\n")
        return 2
    top = git(".", "rev-parse", "--show-toplevel")
    top.check_returncode()
    root = Path(top.stdout.strip())
    environment = FrozenOrderedDict({
        **os.environ,
        "SM_LOCK": os.environ.get("SM_LOCK") or str(root / LOCK),
    })
    jobs = played_jobs(
        root,
        selectors=args.selectors,
        environment=environment,
        diagnostic=args.diagnostic,
    )
    mode = "diagnostic" if args.diagnostic else "reviewed"
    receipt = run_context.execute(
        "played",
        jobs,
        root=root,
        environment=environment,
        inputs=FrozenOrderedDict({
            **run_context.installed_inputs(root, environment),
            "mode": mode,
            "selectors": " ".join(args.selectors),
        }),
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
