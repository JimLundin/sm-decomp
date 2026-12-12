import os
import sys
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from pathlib import Path
from shlex import join
from typing import Final, final
lazy from collections.abc import Callable, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict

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

VERIFY: Final = Path("crates/verify")


def transition() -> int:
    return check_replay_transition.check(ROOT)


def replay_build(
    checkout: Path, *, package: str, environment: Mapping[str, str]
) -> FrozenList[BuildRequest]:
    if environment.get("SM_REPLAY_BIN"):
        return FrozenList()
    return FrozenList((
        BuildRequest(
            context=BuildContext(
                checkout=checkout,
                target_dir=Path(
                    environment.get("CARGO_TARGET_DIR") or "target"
                ),
                profile="verify",
                cargo=environment.get("CARGO") or "cargo",
            ),
            target=CargoTarget(
                package_id=package, name="replay", kind="bin", test=False
            ),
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


def verify_package(checkout: Path, *, environment: Mapping[str, str]) -> str:
    directory = checkout / VERIFY
    packages = workspace_packages(
        checkout, cargo=environment.get("CARGO") or "cargo"
    )
    match packages.get(directory):
        case str() as package:
            return package
        case _:
            raise KeyError(directory)


def built_binary(
    artifacts: Mapping[BuildRequest, Path], *, builds: Sequence[BuildRequest]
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


def reproduction(name: str, *, extra: Sequence[str], raw: bool) -> str:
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


def output(result: process.Finished) -> int:
    _ = sys.stdout.write(result.stdout.decode("utf-8", errors="replace"))
    _ = sys.stderr.write(result.stderr.decode("utf-8", errors="replace"))
    return result.status


def announce(
    name: str, *, checkout: Path, extra: Sequence[str], raw: bool
) -> None:
    head = git(str(checkout), "rev-parse", "HEAD")
    head.check_returncode()
    revision = head.stdout.strip()
    command = reproduction(name, extra=extra, raw=raw)
    print(f"Reproduce on {revision} with {command}", flush=True)


def run_case(name: str, *, extra: Sequence[str], raw: bool = False) -> int:
    if status := preflight(extra, raw=raw):
        return status
    checkout = Path.cwd()
    environment = FrozenOrderedDict(os.environ)
    announce(name, checkout=checkout, extra=extra, raw=raw)
    observed, options = extract_write(extra)
    override = environment.get("SM_REPLAY_BIN")
    builds = replay_build(
        checkout,
        package=""
        if override
        else verify_package(checkout, environment=environment),
        environment=environment,
    )
    status = 1

    def check(
        artifacts: Mapping[BuildRequest, Path], *, scratch: Path
    ) -> JobResult:
        nonlocal status
        binary = override or built_binary(artifacts, builds=builds)
        detail = scratch / "case.toml"
        command = compare(
            environment,
            binary=binary,
            selection=("--case", name),
            extra=(*options, "--write", str(detail)),
            raw=raw,
        )
        status = output(process.run(command, environment=environment))
        if not detail.is_file():
            return JobResult(outcome="failed")
        if observed is not None:
            publish(observed, data=detail.read_bytes())
        return JobResult(
            outcome="failed" if status else "passed",
            receipts=FrozenList((detail,)),
        )

    receipt = run_context.execute(
        "case-raw" if raw else "case",
        jobs=(Job(name=name, builds=builds, run=check),),
        root=checkout,
        environment=environment,
        inputs=FrozenOrderedDict[str, str]() if raw else None,
    )
    return 0 if receipt.passed else status or 1


def baseline_parts(
    binary: str,
    *,
    scratch: Path,
    environment: Mapping[str, str],
    count: int,
    witness: Callable[[], JobResult],
) -> tuple[JobResult, FrozenList[str]]:
    with ThreadPoolExecutor(max_workers=count + 1) as pool:
        witnessed = pool.submit(witness)
        checked = FrozenList(
            pool.submit(
                process.run,
                compare(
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
                environment=environment,
            )
            for shard in range(count)
        )
        failed = FrozenList(
            failure
            for shard, future in enumerate(checked)
            if (failure := shard_failure(shard, finished=future.result()))
        )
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
    ), failed


def shard_failure(shard: int, *, finished: process.Finished) -> str | None:
    status = finished.status
    log = (finished.stdout + finished.stderr).decode("utf-8", errors="replace")
    print(part_report(f"shard-{shard}", status=status, log=log), flush=True)
    if status:
        return last_line(f"shard-{shard}", log=log)
    return None


def report_failures(named: Sequence[str], *, passed: bool) -> None:
    if not passed and named:
        print(failed_line(named), flush=True)


def baseline_refusal(checkout: Path, *, environment: Mapping[str, str]) -> int:
    if status := check_cache(environment.get("SM_CACHE"), root=checkout):
        return status
    if missing := missing_input(environment):
        print(missing, file=sys.stderr)
        return 2
    return transition()


def reported_witness(
    witness: Job,
    *,
    artifacts: Mapping[BuildRequest, Path],
    scratch: Path,
    log: Sequence[str],
) -> JobResult:
    location = scratch / "witnesses"
    location.mkdir()
    result = witness.run(artifacts, scratch=location)
    print(
        part_report(
            "witnesses",
            status=int(result.outcome != "passed"),
            log="\n".join(log),
        ),
        flush=True,
    )
    return result


def run_baseline(receipt: str) -> int:
    checkout = Path.cwd()
    environment = FrozenOrderedDict(os.environ)
    if status := baseline_refusal(checkout, environment=environment):
        return status
    observed = Path(receipt)
    package = verify_package(checkout, environment=environment)
    builds = replay_build(checkout, package=package, environment=environment)
    witness_log: list[str] = []
    shard_failures = FrozenList[str]()
    witness = witnesses.job(
        checkout,
        package=package,
        target="",
        log=witness_log.append,
        environment=environment,
    )
    status = 1

    def baseline(
        artifacts: Mapping[BuildRequest, Path], *, scratch: Path
    ) -> JobResult:
        nonlocal status, shard_failures
        binary = environment.get("SM_REPLAY_BIN") or built_binary(
            artifacts, builds=builds
        )
        listed = process.run((binary, "list", INDEX), environment=environment)
        if listed.status:
            status = output(listed)
            return JobResult(outcome="failed")
        count = shards(environment, cases=len(listed.stdout.splitlines()))

        parts, shard_failures = baseline_parts(
            binary,
            scratch=scratch,
            environment=environment,
            count=count,
            witness=partial(
                reported_witness,
                witness,
                artifacts=artifacts,
                scratch=scratch,
                log=witness_log,
            ),
        )
        if parts.outcome != "passed":
            return parts
        detail = scratch / "baseline.toml"
        command = merge(binary, logs=scratch, receipt=str(detail), count=count)
        status = output(process.run(command, environment=environment))
        if status or not detail.is_file():
            return JobResult(outcome="failed", receipts=parts.receipts)
        publish(observed, data=detail.read_bytes())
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
class BaselineArguments:
    receipt: str = ""


@final
class CaseArguments:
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
        return run_case(parsed.name, extra=FrozenList(extra), raw=parsed.raw)
    except ValueError as error:
        parser.error(str(error))
