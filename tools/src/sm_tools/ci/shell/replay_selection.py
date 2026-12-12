import argparse
import os
import shlex
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import field
from functools import partial
from pathlib import Path
from typing import final
lazy from collections.abc import Callable, Mapping, Sequence

from std.collections import FrozenList
from std.record import record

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
from sm_tools.ci.shell import check_replay_transition, witnesses
from sm_tools.ci.shell.replay_data import check_cache
from sm_tools.core.engine_runner import (
    BuildContext,
    BuildRequest,
    CargoTarget,
    failed_line,
)
from sm_tools.shell import process, run_context
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.engine_runner import (
    Job,
    JobResult,
    publish,
    workspace_packages,
)
from sm_tools.shell.process import git

VERIFY = Path("crates/verify")


def transition() -> int:
    return check_replay_transition.check(ROOT)


def replay_build(
    checkout: Path, package: str, environment: Mapping[str, str]
) -> FrozenList[BuildRequest]:
    if environment.get("SM_REPLAY_BIN"):
        return FrozenList()
    return FrozenList((
        BuildRequest(
            BuildContext(
                checkout,
                Path(environment.get("CARGO_TARGET_DIR") or "target"),
                "verify",
                cargo=environment.get("CARGO") or "cargo",
            ),
            CargoTarget(package, "replay", "bin", test=False),
        ),
    ))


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


def verify_package(checkout: Path, environment: Mapping[str, str]) -> str:
    directory = checkout / VERIFY
    packages = workspace_packages(checkout, environment.get("CARGO") or "cargo")
    match packages.get(directory):
        case str() as package:
            return package
        case _:
            raise KeyError(directory)


def built_binary(
    artifacts: Mapping[BuildRequest, Path], builds: Sequence[BuildRequest]
) -> str:
    match FrozenList(artifacts.get(request) for request in builds):
        case (Path() as path, *_):
            return str(path)
        case _:
            raise KeyError(builds)


def preflight(extra: Sequence[str], *, raw: bool) -> int:
    if not raw:
        return transition()
    if "--baseline" in extra:
        message = "a raw case cannot compare with a baseline"
        raise ValueError(message)
    return 0


def reproduction(name: str, extra: Sequence[str], *, raw: bool) -> str:
    return shlex.join((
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


def output(result: process.Finished) -> int:
    _ = sys.stdout.write(result.stdout.decode("utf-8", errors="replace"))
    _ = sys.stderr.write(result.stderr.decode("utf-8", errors="replace"))
    return result.status


def announce(checkout: Path, *, command: str) -> None:
    head = git(str(checkout), "rev-parse", "HEAD")
    head.check_returncode()
    revision = head.stdout.strip()
    _ = sys.stdout.write(f"Reproduce on {revision} with {command}\n")
    _ = sys.stdout.flush()


def run_case(name: str, extra: FrozenList[str], *, raw: bool = False) -> int:
    if status := preflight(extra, raw=raw):
        return status
    checkout = Path.cwd()
    environment = dict(os.environ)
    announce(checkout, command=reproduction(name, extra, raw=raw))
    observed, options = extract_write(extra)
    override = environment.get("SM_REPLAY_BIN")
    builds = replay_build(
        checkout,
        "" if override else verify_package(checkout, environment),
        environment,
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
            binary,
            ("--case", name),
            (*options, "--write", str(detail)),
            raw=raw,
        )
        status = output(process.run(command, environment=environment))
        if not detail.is_file():
            return JobResult("failed")
        if observed is not None:
            publish(observed, detail.read_bytes())
        return JobResult(
            "failed" if status else "passed", FrozenList((detail,))
        )

    receipt = run_context.execute(
        "case-raw" if raw else "case",
        (Job(name, builds, check),),
        root=checkout,
        environment=environment,
        inputs={} if raw else None,
    )
    return 0 if receipt.passed else status or 1


def baseline_parts(
    binary: str,
    scratch: Path,
    environment: Mapping[str, str],
    count: int,
    witness: Callable[[], JobResult],
) -> tuple[JobResult, FrozenList[str]]:
    with ThreadPoolExecutor(max_workers=count + 1) as pool:
        witnessed = pool.submit(witness)
        checked = [
            pool.submit(
                process.run,
                compare(
                    environment,
                    binary,
                    ("--all",),
                    (
                        "--shard",
                        f"{shard}/{count}",
                        "--write",
                        shard_receipt(scratch, shard),
                    ),
                ),
                environment=environment,
            )
            for shard in range(count)
        ]
        failed: list[str] = []
        for shard, future in enumerate(checked):
            result = future.result()
            status = result.status
            log = (result.stdout + result.stderr).decode(
                "utf-8", errors="replace"
            )
            _ = sys.stdout.write(
                f"{part_report(f'shard-{shard}', status, log)}\n"
            )
            _ = sys.stdout.flush()
            if status:
                failed.append(last_line(f"shard-{shard}", log))
        witnesses = witnessed.result()
    passed = witnesses.outcome == "passed" and not failed
    details = FrozenList((
        *witnesses.receipts,
        *(
            detail
            for shard in range(count)
            if (detail := Path(shard_receipt(scratch, shard))).is_file()
        ),
    ))
    return JobResult("passed" if passed else "failed", details), FrozenList(
        failed
    )


def report_failures(named: Sequence[str], *, passed: bool) -> None:
    if not passed and named:
        _ = sys.stdout.write(f"{failed_line(named)}\n")
        _ = sys.stdout.flush()


def baseline_refusal(checkout: Path, *, environment: Mapping[str, str]) -> int:
    if status := check_cache(environment.get("SM_CACHE"), checkout):
        return status
    if missing := missing_input(environment):
        _ = sys.stderr.write(f"{missing}\n")
        return 2
    return transition()


def witnessed(
    witness: Job,
    *,
    artifacts: Mapping[BuildRequest, Path],
    scratch: Path,
    log: Sequence[str],
) -> JobResult:
    location = scratch / "witnesses"
    location.mkdir()
    result = witness.run(artifacts, location)
    report = part_report(
        "witnesses", int(result.outcome != "passed"), "\n".join(log)
    )
    _ = sys.stdout.write(f"{report}\n")
    _ = sys.stdout.flush()
    return result


@final
@record
class BaselineInputs:
    environment: Mapping[str, str]
    builds: FrozenList[BuildRequest]
    witness: Job
    witness_log: Sequence[str]
    observed: Path


@final
@record
class Baselined:
    result: JobResult
    status: int = 1
    shard_failures: FrozenList[str] = field(default_factory=FrozenList)


def baselined(
    inputs: BaselineInputs,
    *,
    artifacts: Mapping[BuildRequest, Path],
    scratch: Path,
) -> Baselined:
    environment = inputs.environment
    binary = environment.get("SM_REPLAY_BIN") or built_binary(
        artifacts, inputs.builds
    )
    listed = process.run((binary, "list", INDEX), environment=environment)
    if listed.status:
        return Baselined(result=JobResult("failed"), status=output(listed))
    count = shards(environment, len(listed.stdout.splitlines()))
    run_witnesses = partial(
        witnessed,
        inputs.witness,
        artifacts=artifacts,
        scratch=scratch,
        log=inputs.witness_log,
    )
    parts, shard_failures = baseline_parts(
        binary, scratch, environment, count, run_witnesses
    )
    if parts.outcome != "passed":
        return Baselined(result=parts, shard_failures=shard_failures)
    detail = scratch / "baseline.toml"
    command = merge(binary, scratch, str(detail), count)
    status = output(process.run(command, environment=environment))
    if status or not detail.is_file():
        return Baselined(
            result=JobResult("failed", parts.receipts),
            status=status,
            shard_failures=shard_failures,
        )
    publish(inputs.observed, detail.read_bytes())
    return Baselined(
        result=JobResult("passed", FrozenList((*parts.receipts, detail))),
        status=status,
        shard_failures=shard_failures,
    )


def run_baseline(receipt: str) -> int:
    checkout = Path.cwd()
    environment = dict(os.environ)
    if status := baseline_refusal(checkout, environment=environment):
        return status
    package = verify_package(checkout, environment)
    witness_log: list[str] = []
    inputs = BaselineInputs(
        environment=environment,
        builds=replay_build(checkout, package, environment),
        witness=witnesses.job(
            checkout, package, "", witness_log.append, environment=environment
        ),
        witness_log=witness_log,
        observed=Path(receipt),
    )
    done = Baselined(result=JobResult("failed"))

    def baseline(
        artifacts: Mapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        nonlocal done
        done = baselined(inputs, artifacts=artifacts, scratch=scratch)
        return done.result

    builds = FrozenList((*inputs.builds, *inputs.witness.builds))
    result = run_context.execute(
        "baseline",
        (Job("baseline", builds, baseline),),
        root=checkout,
        environment=environment,
    )
    report_failures(
        (*failures(witness_log), *done.shard_failures), passed=result.passed
    )
    return 0 if result.passed else done.status or 1


class BaselineArguments(argparse.Namespace):
    receipt: str = ""


class CaseArguments(argparse.Namespace):
    name: str = ""
    raw: bool = False


def baseline(args: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(prog="run baseline")
    _ = parser.add_argument("receipt", metavar="RECEIPT")
    parsed = parser.parse_args(args, namespace=BaselineArguments())
    return run_baseline(parsed.receipt)


def case(args: Sequence[str]) -> int:
    parser = argparse.ArgumentParser(prog="run case", allow_abbrev=False)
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
