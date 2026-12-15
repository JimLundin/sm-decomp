import os
import sys
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from queue import SimpleQueue
from shlex import join
from subprocess import CompletedProcess
from typing import final
lazy from collections.abc import Callable

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Err, catching
lazy from std.collections import (
    OrderedSequence,
    ReadableMapping,
    ReadableSequence,
)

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
from sm_tools.ci.shell.check_replay_transition import check
from sm_tools.ci.shell.replay_data import check_cache
from sm_tools.ci.shell.witnesses import job
from sm_tools.core.engine_runner import BuildRequest, failed_line
from sm_tools.shell import process, run_context
from sm_tools.shell.engine_runner import Job, JobResult, publish
from sm_tools.shell.git import git
from sm_tools.shell.replay_binary import replay_build, verify_package


def extract_write(
    extra: ReadableSequence[str],
) -> tuple[Path | None, FrozenList[str]]:
    if "--write" not in extra:
        return None, FrozenList(extra)
    index = next(
        index for index, option in enumerate(extra) if option == "--write"
    )
    match extra[index + 1 :]:
        case (path, *rest) if "--write" not in rest:
            return Path(path), FrozenList((*extra[:index], *rest))
        case _:
            message = "--write requires one output path"
            raise ValueError(message)


def built_binary(
    artifacts: ReadableMapping[BuildRequest, Path],
    builds: ReadableSequence[BuildRequest],
) -> str:
    match FrozenList(artifacts.get(request) for request in builds):
        case (Path() as path, *_):
            return str(path)
        case _:
            raise KeyError(builds)


def preflight(
    extra: ReadableSequence[str], *, raw: bool, checkout: Path
) -> int:
    if not raw:
        return check(checkout)
    if "--baseline" in extra:
        message = "a raw case cannot compare with a baseline"
        raise ValueError(message)
    return 0


def reproduction(name: str, extra: ReadableSequence[str], *, raw: bool) -> str:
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


def announced(
    checkout: Path, name: str, *, arguments: ReadableSequence[str], raw: bool
) -> None:
    head = git(str(checkout), "rev-parse", "HEAD")
    head.check_returncode()
    command = reproduction(name, arguments, raw=raw)
    _ = sys.stdout.write(f"Reproduce on {head.stdout.strip()} with {command}\n")
    _ = sys.stdout.flush()


@final
@record
class Case:
    name: str
    options: FrozenList[str]
    observed: Path | None
    raw: bool
    environment: FrozenOrderedDict[str, str]
    builds: FrozenList[BuildRequest]

    def run(
        self, binary: str, *, scratch: Path, statuses: SimpleQueue[int]
    ) -> JobResult:
        detail = scratch / "case.toml"
        command = compare(
            self.environment,
            binary=binary,
            selection=("--case", self.name),
            extra=(*self.options, "--write", str(detail)),
            raw=self.raw,
        )
        status = output(process.output(*command, env=self.environment))
        statuses.put(status)
        if not detail.is_file():
            return JobResult(outcome="failed")
        if self.observed is not None:
            publish(self.observed, detail.read_bytes())
        return JobResult(
            outcome="failed" if status else "passed",
            receipts=FrozenList((detail,)),
        )

    def execute(self, checkout: Path) -> int:
        statuses = SimpleQueue[int]()

        def observe(
            artifacts: ReadableMapping[BuildRequest, Path], scratch: Path
        ) -> JobResult:
            binary = self.environment.get("SM_REPLAY_BIN") or built_binary(
                artifacts, self.builds
            )
            return self.run(binary, scratch=scratch, statuses=statuses)

        receipt = run_context.execute(
            "case-raw" if self.raw else "case",
            jobs=(Job(name=self.name, builds=self.builds, run=observe),),
            root=checkout,
            environment=self.environment,
            inputs=FrozenOrderedDict[str, str]() if self.raw else None,
        )
        return 0 if receipt.passed else exit_code(statuses)


def exit_code(statuses: SimpleQueue[int]) -> int:
    return (statuses.get_nowait() or 1) if not statuses.empty() else 1


def run_case(
    name: str,
    extra: ReadableSequence[str],
    *,
    raw: bool = False,
    environment: ReadableMapping[str, str] | None = None,
) -> int:
    checkout = Path.cwd()
    if status := preflight(extra, raw=raw, checkout=checkout):
        return status
    settings = (
        environment
        if environment is not None
        else FrozenOrderedDict.of(os.environ)
    )
    announced(checkout, name, arguments=extra, raw=raw)
    observed, options = extract_write(extra)
    builds = (
        FrozenList[BuildRequest]()
        if settings.get("SM_REPLAY_BIN")
        else replay_build(
            checkout,
            package=verify_package(checkout, settings),
            environment=settings,
        )
    )
    return Case(
        name=name,
        options=options,
        observed=observed,
        raw=raw,
        environment=FrozenOrderedDict(settings.items()),
        builds=builds,
    ).execute(checkout)


def baseline_parts(
    binary: str,
    scratch: Path,
    *,
    environment: ReadableMapping[str, str],
    count: int,
    witness: Callable[[], JobResult],
) -> tuple[JobResult, FrozenList[str]]:
    with ThreadPoolExecutor(max_workers=count + 1) as pool:
        witnessed = pool.submit(witness)
        checked = FrozenList(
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
        )
        failed = FrozenList(
            failure
            for shard, future in enumerate(checked)
            if (failure := shard_failure(shard, future.result())) is not None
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


def shown(text: str) -> None:
    _ = sys.stdout.write(f"{text}\n")
    _ = sys.stdout.flush()


def shard_failure(shard: int, result: CompletedProcess[bytes]) -> str | None:
    label = f"shard-{shard}"
    log = (result.stdout + result.stderr).decode("utf-8", errors="replace")
    shown(part_report(label, status=result.returncode, log=log))
    return last_line(label, log=log) if result.returncode else None


def baseline_preflight(
    checkout: Path, environment: ReadableMapping[str, str]
) -> int:
    if status := check_cache(environment.get("SM_CACHE"), checkout):
        return status
    if missing := missing_input(environment):
        _ = sys.stderr.write(f"{missing}\n")
        return 2
    return check(checkout)


@final
class Baseline:
    def __init__(
        self,
        *,
        observed: Path,
        environment: ReadableMapping[str, str],
        builds: ReadableSequence[BuildRequest],
        witness: Job,
        witness_log: SimpleQueue[str],
    ) -> None:
        self.observed = observed
        self.environment = environment
        self.builds = FrozenList(builds)
        self.witness = witness
        self.witness_log = witness_log
        self.statuses = SimpleQueue[int]()
        self.shard_failures = SimpleQueue[OrderedSequence[str]]()

    def run_witnesses(
        self, artifacts: ReadableMapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        location = scratch / "witnesses"
        location.mkdir()
        result = self.witness.run(artifacts, location)
        lines = FrozenList(
            self.witness_log.get_nowait()
            for _ in range(self.witness_log.qsize())
        )
        shown(
            part_report(
                "witnesses",
                status=int(result.outcome != "passed"),
                log="\n".join(lines),
            )
        )
        self.shard_failures.put(failures(lines))
        return result

    def merge_parts(
        self,
        binary: str,
        *,
        scratch: Path,
        count: int,
        parts: JobResult,
    ) -> JobResult:
        detail = scratch / "baseline.toml"
        command = merge(binary, logs=scratch, receipt=str(detail), count=count)
        status = output(process.output(*command, env=self.environment))
        self.statuses.put(status)
        if status or not detail.is_file():
            return JobResult(outcome="failed", receipts=parts.receipts)
        publish(self.observed, detail.read_bytes())
        return JobResult(
            outcome="passed",
            receipts=FrozenList((*parts.receipts, detail)),
        )

    def run(
        self, artifacts: ReadableMapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        binary = self.environment.get("SM_REPLAY_BIN") or built_binary(
            artifacts, self.builds
        )
        listed = process.output(binary, "list", INDEX, env=self.environment)
        if listed.returncode:
            self.statuses.put(output(listed))
            return JobResult(outcome="failed")
        count = shards(self.environment, cases=len(listed.stdout.splitlines()))

        def run_witnesses() -> JobResult:
            return self.run_witnesses(artifacts, scratch)

        parts, failed = baseline_parts(
            binary,
            scratch,
            environment=self.environment,
            count=count,
            witness=run_witnesses,
        )
        self.shard_failures.put(failed)
        if parts.outcome != "passed":
            return parts
        return self.merge_parts(
            binary, scratch=scratch, count=count, parts=parts
        )

    def execute(self, checkout: Path) -> int:
        result = run_context.execute(
            "baseline",
            jobs=(
                Job(
                    name="baseline",
                    builds=FrozenList((*self.builds, *self.witness.builds)),
                    run=self.run,
                ),
            ),
            root=checkout,
            environment=self.environment,
        )
        if result.passed:
            return 0
        if named := FrozenList((
            *failures(
                FrozenList(
                    self.witness_log.get_nowait()
                    for _ in range(self.witness_log.qsize())
                )
            ),
            *(
                line
                for _ in range(self.shard_failures.qsize())
                for line in self.shard_failures.get_nowait()
            ),
        )):
            shown(failed_line(named))
        return exit_code(self.statuses)


def run_baseline(
    receipt: str, *, environment: ReadableMapping[str, str] | None = None
) -> int:
    checkout = Path.cwd()
    settings = (
        environment
        if environment is not None
        else FrozenOrderedDict.of(os.environ)
    )
    if status := baseline_preflight(checkout, settings):
        return status
    package = verify_package(checkout, settings)
    builds = replay_build(checkout, package=package, environment=settings)
    log = SimpleQueue[str]()
    witness = job(
        checkout, package, target="", log=log.put, environment=settings
    )
    return Baseline(
        observed=Path(receipt),
        environment=settings,
        builds=builds,
        witness=witness,
        witness_log=log,
    ).execute(checkout)


@final
class BaselineArguments:
    receipt: str = ""


@final
class CaseArguments:
    name: str = ""
    raw: bool = False


def baseline(
    args: ReadableSequence[str],
    *,
    environment: ReadableMapping[str, str] | None = None,
) -> int:
    parser = ArgumentParser(prog="run baseline")
    _ = parser.add_argument("receipt", metavar="RECEIPT")
    parsed = parser.parse_args(args, namespace=BaselineArguments())
    return run_baseline(parsed.receipt, environment=environment)


def case(
    args: ReadableSequence[str],
    *,
    environment: ReadableMapping[str, str] | None = None,
) -> int:
    parser = ArgumentParser(prog="run case", allow_abbrev=False)
    _ = parser.add_argument("name", metavar="ID")
    _ = parser.add_argument(
        "--raw",
        action="store_true",
        help="report observations from explicit --cache, --rom, --native and --bundle",
    )
    parsed, extra = parser.parse_known_args(args, namespace=CaseArguments())
    result = catching(ValueError)(run_case)(
        parsed.name,
        FrozenList(extra),
        raw=parsed.raw,
        environment=environment,
    )
    if isinstance(result, Err):
        parser.error(str(result.error))
    return result.value
