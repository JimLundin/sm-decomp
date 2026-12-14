import argparse
import os
import sys
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from shlex import join
from subprocess import CompletedProcess
from typing import final
lazy from collections.abc import Callable, Mapping, Sequence

from std.collections import FrozenList

from sm_tools.ci.core.replay_selection import (
    INDEX,
    compare,
    last_line,
    merge,
    missing_input,
    part_report,
    shard_receipt,
    shards,
)
from sm_tools.ci.core.witnesses import failures
from sm_tools.ci.shell import check_replay_transition
from sm_tools.ci.shell.replay_data import check_cache
from sm_tools.ci.shell.witnesses import job
from sm_tools.core.engine_runner import BuildRequest, failed_line
from sm_tools.shell import process, run_context
from sm_tools.shell.engine_runner import Job, JobResult, publish
from sm_tools.shell.git import git
from sm_tools.shell.replay_binary import replay_build, verify_package


def transition(checkout: Path) -> int:
    return check_replay_transition.check(checkout)


def extract_write(extra: Sequence[str]) -> tuple[Path | None, FrozenList[str]]:
    if "--write" not in extra:
        return None, FrozenList(extra)
    index = extra.index("--write")
    match extra[index + 1 :]:
        case (path, *rest) if "--write" not in rest:
            return Path(path), FrozenList((*extra[:index], *rest))
        case _:
            message = "--write requires one output path"
            raise ValueError(message)


def built_binary(
    artifacts: Mapping[BuildRequest, Path], builds: Sequence[BuildRequest]
) -> str:
    match FrozenList(artifacts.get(request) for request in builds):
        case (Path() as path, *_):
            return str(path)
        case _:
            raise KeyError(builds)


def preflight(extra: Sequence[str], *, raw: bool, checkout: Path) -> int:
    if not raw:
        return transition(checkout)
    if "--baseline" in extra:
        message = "a raw case cannot compare with a baseline"
        raise ValueError(message)
    return 0


def reproduction(name: str, extra: Sequence[str], *, raw: bool) -> str:
    return join((
        "uv",
        "run",
        "--locked",
        "--project",
        "tools",
        "run",
        "case",
        name,
        *(("--raw",) if raw else ()),
        *extra,
    ))


def output(result: CompletedProcess[bytes]) -> int:
    _ = sys.stdout.write(result.stdout.decode("utf-8", errors="replace"))
    _ = sys.stderr.write(result.stderr.decode("utf-8", errors="replace"))
    return result.returncode


def run_case(name: str, extra: FrozenList[str], *, raw: bool = False) -> int:
    checkout = Path.cwd()
    if status := preflight(extra, raw=raw, checkout=checkout):
        return status
    environment = dict(os.environ)
    head = git(str(checkout), "rev-parse", "HEAD")
    head.check_returncode()
    revision = head.stdout.strip()
    command = reproduction(name, extra, raw=raw)
    print(f"Reproduce on {revision} with {command}", flush=True)
    observed, options = extract_write(extra)
    override = environment.get("SM_REPLAY_BIN")
    builds = replay_build(
        checkout,
        package="" if override else verify_package(checkout, environment),
        environment=environment,
    )
    status = 1

    def check(
        artifacts: Mapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        nonlocal status
        binary = override or built_binary(artifacts, builds)
        detail = scratch / "case.toml"
        command = compare(
            environment,
            binary=binary,
            selection=("--case", name),
            extra=(*options, "--write", str(detail)),
            raw=raw,
        )
        status = output(process.output(*command, env=environment))
        if not detail.is_file():
            return JobResult(outcome="failed")
        if observed is not None:
            publish(observed, detail.read_bytes())
        return JobResult(
            outcome="failed" if status else "passed",
            receipts=FrozenList((detail,)),
        )

    receipt = run_context.execute(
        "case-raw" if raw else "case",
        jobs=(Job(name=name, builds=builds, run=check),),
        root=checkout,
        environment=environment,
        inputs={} if raw else None,
    )
    return 0 if receipt.passed else status or 1


def baseline_parts(
    binary: str,
    scratch: Path,
    *,
    environment: Mapping[str, str],
    count: int,
    witness: Callable[[], JobResult],
) -> tuple[JobResult, FrozenList[str]]:
    with ThreadPoolExecutor(max_workers=count + 1) as pool:
        witnessed = pool.submit(witness)
        checked = [
            pool.submit(
                process.output,
                *compare(
                    environment,
                    binary=binary,
                    selection=("--all",),
                    extra=(
                        "--shard",
                        f"{shard}/{count}",
                        "--write",
                        shard_receipt(scratch, shard=shard),
                    ),
                ),
                env=environment,
            )
            for shard in range(count)
        ]
        failed: list[str] = []
        for shard, future in enumerate(checked):
            result = future.result()
            status = result.returncode
            log = (result.stdout + result.stderr).decode(
                "utf-8", errors="replace"
            )
            print(
                part_report(f"shard-{shard}", status=status, log=log),
                flush=True,
            )
            if status:
                failed.append(last_line(f"shard-{shard}", log=log))
        witnesses = witnessed.result()
    passed = witnesses.outcome == "passed" and not failed
    details = FrozenList((
        *witnesses.receipts,
        *(
            detail
            for shard in range(count)
            if (detail := Path(shard_receipt(scratch, shard=shard))).is_file()
        ),
    ))
    return JobResult(
        outcome="passed" if passed else "failed", receipts=details
    ), FrozenList(failed)


def report_failures(named: Sequence[str], *, passed: bool) -> None:
    if not passed and named:
        print(failed_line(named), flush=True)


def run_baseline(receipt: str) -> int:
    checkout = Path.cwd()
    environment = dict(os.environ)
    if status := check_cache(environment.get("SM_CACHE"), checkout):
        return status
    if missing := missing_input(environment):
        print(missing, file=sys.stderr)
        return 2
    if status := transition(checkout):
        return status
    observed = Path(receipt)
    package = verify_package(checkout, environment)
    builds = replay_build(checkout, package=package, environment=environment)
    witness_log: list[str] = []
    shard_failures = FrozenList[str]()
    witness = job(
        checkout,
        package,
        target="",
        log=witness_log.append,
        environment=environment,
    )
    status = 1

    def baseline(
        artifacts: Mapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        nonlocal status, shard_failures
        binary = environment.get("SM_REPLAY_BIN") or built_binary(
            artifacts, builds
        )
        listed = process.output(binary, "list", INDEX, env=environment)
        if listed.returncode:
            status = output(listed)
            return JobResult(outcome="failed")
        count = shards(environment, cases=len(listed.stdout.splitlines()))

        def run_witnesses() -> JobResult:
            location = scratch / "witnesses"
            location.mkdir()
            result = witness.run(artifacts, location)
            print(
                part_report(
                    "witnesses",
                    status=int(result.outcome != "passed"),
                    log="\n".join(witness_log),
                ),
                flush=True,
            )
            return result

        parts, shard_failures = baseline_parts(
            binary,
            scratch,
            environment=environment,
            count=count,
            witness=run_witnesses,
        )
        if parts.outcome != "passed":
            return parts
        detail = scratch / "baseline.toml"
        command = merge(binary, logs=scratch, receipt=str(detail), count=count)
        status = output(process.output(*command, env=environment))
        if status or not detail.is_file():
            return JobResult(outcome="failed", receipts=parts.receipts)
        publish(observed, detail.read_bytes())
        return JobResult(
            outcome="passed", receipts=FrozenList((*parts.receipts, detail))
        )

    result = run_context.execute(
        "baseline",
        jobs=(
            Job(
                name="baseline",
                builds=FrozenList((*builds, *witness.builds)),
                run=baseline,
            ),
        ),
        root=checkout,
        environment=environment,
    )
    report_failures(
        (*failures(witness_log), *shard_failures), passed=result.passed
    )
    return 0 if result.passed else status or 1


@final
class BaselineArguments(argparse.Namespace):
    receipt: str = ""


@final
class CaseArguments(argparse.Namespace):
    name: str = ""
    raw: bool = False


def baseline(args: Sequence[str]) -> int:
    parser = ArgumentParser(prog="run baseline")
    _ = parser.add_argument("receipt", metavar="RECEIPT")
    parsed = parser.parse_args(args, namespace=BaselineArguments())
    return run_baseline(parsed.receipt)


def case(args: Sequence[str]) -> int:
    parser = ArgumentParser(prog="run case", allow_abbrev=False)
    _ = parser.add_argument("name", metavar="ID")
    _ = parser.add_argument(
        "--raw",
        action="store_true",
        help="report observations from explicit --cache, --rom, --native and --bundle",
    )
    parsed, extra = parser.parse_known_args(args, namespace=CaseArguments())
    try:
        return run_case(parsed.name, FrozenList(extra), raw=parsed.raw)
    except ValueError as error:
        parser.error(str(error))
