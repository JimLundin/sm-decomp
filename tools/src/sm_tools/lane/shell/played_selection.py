import re
import sys
from argparse import ArgumentParser
from os import environ
from pathlib import Path
from typing import Final, final

from std.collections import FrozenList, FrozenOrderedDict
from std.result import Err, catching
lazy from std.collections import (
    OrderedSequence,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.ci.core.replay_data import LOCK
from sm_tools.ci.core.replay_selection import PLAYED_TEST
from sm_tools.ci.core.witnesses import single_test
from sm_tools.ci.shell.witnesses import witness_completion
from sm_tools.core.engine_runner import BuildContext, BuildRequest, CargoTarget
from sm_tools.shell import run_context
from sm_tools.shell.engine_runner import Job, JobResult, workspace_packages
from sm_tools.shell.git import git
from sm_tools.shell.process import tee
lazy from sm_tools.core.engine_runner import CargoPackageId, Receipt

RANGE: Final = re.compile(r"([^/\s]+)/([0-9]+)-([0-9]+)")
REQUIRED: Final = ("SM_CACHE", "SM_ROM")


@final
class Arguments:
    diagnostic: bool = False
    selectors: ReadableSequence[str] = ()


def workspace_package(
    root: Path, *, manifest: Path, cargo: str
) -> CargoPackageId:
    match workspace_packages(root, cargo).get(manifest):
        case None:
            message = f"{manifest} is not a workspace package"
            raise ValueError(message)
        case package:
            return package


def artifact(
    paths: ReadableMapping[BuildRequest, Path], *, request: BuildRequest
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
    selectors: ReadableSequence[str],
    environment: ReadableMapping[str, str],
) -> Job:
    def reviewed(
        paths: ReadableMapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        detail = scratch / "reviewed.toml"
        test_environment = FrozenOrderedDict.of({
            **environment,
            "SM_PLAYED": " ".join(selectors),
            "SM_PLAYED_RECEIPT": str(detail),
        })
        status, text = tee(
            artifact(paths, request=request),
            *single_test(PLAYED_TEST, "--ignored"),
            "--nocapture",
            cwd=str(verify),
            env=test_environment,
        )
        result = catching(ValueError)(witness_completion)(
            PLAYED_TEST, status, stdout=text
        )
        if isinstance(result, Err):
            _ = sys.stderr.write(
                f"played: {PLAYED_TEST} did not complete as the one test\n"
            )
            return JobResult(outcome="incomplete")
        if result.value.passed and not detail.is_file():
            _ = sys.stderr.write("played: the reviewed test wrote no receipt\n")
            return JobResult(outcome="incomplete")
        return JobResult(
            outcome="passed" if result.value.passed else "failed",
            receipts=FrozenList((detail,))
            if detail.is_file()
            else FrozenList(),
        )

    return Job(
        name="reviewed",
        builds=FrozenList((request,)),
        run=reviewed,
    )


def diagnostic_job(
    request: BuildRequest,
    *,
    root: Path,
    selector: str,
    environment: ReadableMapping[str, str],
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
        paths: ReadableMapping[BuildRequest, Path], _scratch: Path
    ) -> JobResult:
        status, _ = tee(
            artifact(paths, request=request),
            *arguments,
            cwd=str(root),
            env=environment,
        )
        return JobResult(outcome="failed" if status else "passed")

    return Job(
        name=f"diagnostic {selector}",
        builds=FrozenList((request,)),
        run=diagnostic,
    )


def played_jobs(
    root: Path,
    *,
    selectors: ReadableSequence[str],
    environment: ReadableMapping[str, str],
    diagnostic: bool,
) -> OrderedSequence[Job]:
    verify = root / "crates/verify"
    cargo = environment.get("CARGO") or "cargo"
    package = workspace_package(root, manifest=verify, cargo=cargo)
    context = BuildContext(
        checkout=root,
        target_dir=root / (environment.get("CARGO_TARGET_DIR") or "target"),
        profile="verify",
        cargo=cargo,
    )
    if diagnostic:
        request = BuildRequest(
            context=context,
            target=CargoTarget(
                package_id=package, name="replay", kind="bin", test=False
            ),
        )
        return FrozenList(
            diagnostic_job(
                request, root=root, selector=selector, environment=environment
            )
            for selector in selectors
        )
    request = BuildRequest(
        context=context,
        target=CargoTarget(
            package_id=package, name="verify", kind="lib", test=True
        ),
    )
    return FrozenList((
        reviewed_job(
            request, verify=verify, selectors=selectors, environment=environment
        ),
    ))


def run(
    arguments: ReadableSequence[str],
    *,
    environment: ReadableMapping[str, str] = environ,
) -> int:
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
        (name for name in REQUIRED if not environment.get(name)), None
    ):
        _ = sys.stderr.write(f"played: set {missing}\n")
        return 2
    top = git(".", "rev-parse", "--show-toplevel")
    top.check_returncode()
    root = Path(top.stdout.strip())
    settings = FrozenOrderedDict.of({
        **environment,
        "SM_LOCK": environment.get("SM_LOCK") or str(root / LOCK),
    })
    jobs = played_jobs(
        root,
        selectors=args.selectors,
        environment=settings,
        diagnostic=args.diagnostic,
    )
    mode = "diagnostic" if args.diagnostic else "reviewed"
    receipt = run_context.execute(
        "played",
        jobs,
        root=root,
        environment=settings,
        inputs=FrozenOrderedDict.of({
            **run_context.installed_inputs(root, settings),
            "mode": mode,
            "selectors": " ".join(args.selectors),
        }),
    )
    return exit_status(receipt, diagnostic=args.diagnostic)


def explicit_cuts(selectors: ReadableSequence[str]) -> bool:
    return bool(selectors) and all(RANGE.fullmatch(row) for row in selectors)


def exit_status(receipt: Receipt, *, diagnostic: bool) -> int:
    if receipt.passed:
        return 0
    if (
        not diagnostic
        and any(job.outcome == "incomplete" for job in receipt.jobs[:1])
        and all(result.outcome == "passed" for result in receipt.builds)
    ):
        return 4
    return 1 if diagnostic else 101
