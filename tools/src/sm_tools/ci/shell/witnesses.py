import sys
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from os import environ, process_cpu_count
from pathlib import Path
from subprocess import CalledProcessError, CompletedProcess
from threading import Event
from typing import Final, final
lazy from collections.abc import Callable

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, catching
lazy from std.collections import ReadableMapping, ReadableSequence

from sm_tools.ci.core.witnesses import (
    DESCRIPTION,
    NAME,
    NAME_ERROR,
    TEST_HELP,
    Completion,
    available,
    discovery_failure,
    inclusion,
    missing,
    passed,
    required,
    single_test,
    verdict_without_output,
)
from sm_tools.core.engine_runner import (
    BuildContext,
    BuildRequest,
    CargoPackageId,
    CargoTarget,
    Outcome,
    Receipt,
    quote,
)
from sm_tools.shell import process
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.engine_runner import Job, JobResult, workspace_packages
from sm_tools.shell.repository_data import read
from sm_tools.shell.run_context import execute

MANIFEST: Final = "required-witnesses.toml"
SEVERITY: Final = FrozenList[Outcome](("incomplete", "failed"))


@final
class Arguments:
    test: str | None = None


def witness_names(path: Path) -> FrozenList[str]:
    groups = read(path, schema=dict[str, FrozenList[str]])
    if not groups or any(
        not group or any(not NAME.fullmatch(name) for name in group)
        for group in groups.values()
    ):
        message = f"{path}: expected nonempty groups of fully qualified tests"
        raise ValueError(message)
    found = required(
        FrozenList(name for group in groups.values() for name in group)
    )
    if isinstance(found, Ok):
        return found.value
    message = f"{path}: {found.error}"
    raise ValueError(message)


def libtest(
    binary: Path, cwd: Path, *args: str, environment: ReadableMapping[str, str]
) -> CompletedProcess[bytes]:
    return process.output(str(binary), *args, cwd=str(cwd), env=environment)


def witness_completion(name: str, status: int, *, stdout: str) -> Completion:
    found = verdict_without_output(name, status, stdout=stdout)
    if isinstance(found, Ok):
        return found.value
    raise ValueError(found.error)


@final
@record
class WitnessResult:
    name: str
    outcome: Outcome
    lines: FrozenList[str] = FrozenList()


def ignore_missing() -> None:
    return None


@final
class Witnesses:
    def __init__(
        self,
        *,
        target: str,
        log: Callable[[str], None],
        environment: ReadableMapping[str, str],
        on_missing: Callable[[], None] = ignore_missing,
    ) -> None:
        self.target = target
        self.log = log
        self.environment = environment
        self.on_missing = on_missing

    def discover(self, binary: Path, verify: Path) -> FrozenOrderedSet[str]:
        listing = libtest(
            binary,
            verify,
            "--list",
            inclusion(selected=bool(self.target)),
            environment=self.environment,
        )
        if listing.returncode:
            raise ValueError(discovery_failure(listing.returncode))
        found = available(listing.stdout.decode("utf-8", errors="replace"))
        if isinstance(found, Ok):
            return found.value
        raise ValueError(found.error)

    @catching(OSError, ValueError)
    def complete_one(
        self, name: str, *, binary: Path, verify: Path
    ) -> Completion:
        finished = libtest(
            binary,
            verify,
            *single_test(name, inclusion(selected=bool(self.target))),
            environment=self.environment,
        )
        return witness_completion(
            name,
            finished.returncode,
            stdout=finished.stdout.decode("utf-8", errors="replace"),
        )

    def run_one(
        self, name: str, *, binary: Path, verify: Path
    ) -> WitnessResult:
        completed = self.complete_one(name, binary=binary, verify=verify)
        if isinstance(completed, Err):
            return WitnessResult(
                name=name,
                outcome="incomplete",
                lines=FrozenList((
                    f"INFRASTRUCTURE FAILURE: {completed.error}",
                )),
            )
        return WitnessResult(
            name=name,
            outcome="passed" if completed.value.passed else "failed",
            lines=completed.value.lines,
        )

    def execute(
        self,
        binary: Path,
        verify: Path,
        *,
        scratch: Path,
        names: ReadableSequence[str],
    ) -> JobResult:
        discovery = catching(OSError, ValueError)(self.discover)(binary, verify)
        if isinstance(discovery, Err):
            self.log(f"INFRASTRUCTURE FAILURE: {discovery.error}")
            return JobResult(outcome="incomplete")
        listed = discovery.value

        absent = missing(names, listed, selected=bool(self.target))
        if absent:
            self.on_missing()
            for line in absent:
                self.log(line)
        results = (
            FrozenList(
                WitnessResult(
                    name=name,
                    outcome="incomplete" if name in listed else "failed",
                )
                for name in names
            )
            if absent
            else self.run_all(binary, verify, names=names)
        )

        output = scratch / "witnesses.toml"
        _ = output.write_text(detail(results), encoding="utf-8")
        return JobResult(
            outcome="failed"
            if absent
            else aggregate(FrozenList(result.outcome for result in results)),
            receipts=FrozenList((output,)),
        )

    def reported(self, result: WitnessResult) -> WitnessResult:
        for line in result.lines:
            self.log(line)
        return result

    def run_all(
        self, binary: Path, verify: Path, *, names: ReadableSequence[str]
    ) -> FrozenList[WitnessResult]:
        with ThreadPoolExecutor(process_cpu_count()) as pool:
            results = FrozenList(
                map(
                    self.reported,
                    pool.map(
                        partial(self.run_one, binary=binary, verify=verify),
                        names,
                    ),
                )
            )

        if all(result.outcome != "incomplete" for result in results):
            self.log(
                passed(
                    FrozenList(
                        result.outcome == "passed" for result in results
                    ),
                    selected=bool(self.target),
                )
            )
        return results

    def job(self, checkout: Path, package: CargoPackageId) -> Job:
        verify = checkout / "crates/verify"
        names = (
            FrozenList((self.target,))
            if self.target
            else witness_names(verify / MANIFEST)
        )
        request = BuildRequest(
            context=BuildContext(
                checkout=checkout,
                target_dir=Path(
                    self.environment.get("CARGO_TARGET_DIR") or "target"
                ),
                profile="verify",
                cargo=self.environment.get("CARGO") or "cargo",
            ),
            target=CargoTarget(
                package_id=package, name="verify", kind="lib", test=True
            ),
        )

        def selected(
            paths: ReadableMapping[BuildRequest, Path], scratch: Path
        ) -> JobResult:
            match paths.get(request):
                case Path() as built:
                    return self.execute(
                        built, verify, scratch=scratch, names=names
                    )
                case _:
                    raise KeyError(request)

        return Job(
            name="witnesses", builds=FrozenList((request,)), run=selected
        )


def detail(results: ReadableSequence[WitnessResult]) -> str:
    return "\n".join(
        line
        for result in results
        for line in (
            "[[witness]]",
            f"name = {quote(result.name)}",
            f"outcome = {quote(result.outcome)}",
            "",
        )
    )


def aggregate(results: ReadableSequence[Outcome]) -> Outcome:
    for outcome in SEVERITY:
        if outcome in results:
            return outcome
    return "passed"


def verify_package(environment: ReadableMapping[str, str]) -> CargoPackageId:
    directory = ROOT / "crates/verify"
    packages = workspace_packages(ROOT, environment.get("CARGO") or "cargo")
    match packages.get(directory):
        case package if package is not None:
            return package
        case _:
            raise KeyError(directory)


def job(
    checkout: Path,
    package: CargoPackageId,
    *,
    target: str,
    log: Callable[[str], None],
    environment: ReadableMapping[str, str],
) -> Job:
    return Witnesses(target=target, log=log, environment=environment).job(
        checkout, package
    )


def exit_status(receipt: Receipt, *, missing_test: bool) -> int:
    if any(build.outcome == "failed" for build in receipt.builds):
        return 2
    first, *_ = receipt.jobs
    if first.outcome == "incomplete":
        return 3
    if missing_test:
        return 4
    return 0 if receipt.passed else 5


def said(line: str) -> None:
    _ = sys.stdout.write(f"{line}\n")
    _ = sys.stdout.flush()


@catching(OSError, TypeError, ValueError, KeyError, CalledProcessError)
def witness_receipt(
    target: str,
    *,
    environment: ReadableMapping[str, str],
    on_missing: Callable[[], None],
) -> Receipt:
    verify = verify_package(environment)
    selected = Witnesses(
        target=target,
        log=said,
        environment=environment,
        on_missing=on_missing,
    )
    return execute(
        f"witnesses {target}" if target else "witnesses",
        jobs=(selected.job(ROOT, verify),),
        root=ROOT,
        environment=environment,
    )


def run(
    args: ReadableSequence[str],
    *,
    environment: ReadableMapping[str, str] = environ,
) -> int:
    parser = ArgumentParser(prog="run witnesses", description=DESCRIPTION)
    _ = parser.add_argument("test", nargs="?", help=TEST_HELP)
    target = parser.parse_args(args, namespace=Arguments()).test or ""
    if target and not NAME.fullmatch(target):
        parser.error(NAME_ERROR)
    missing_test = Event()

    receipt = witness_receipt(
        target, environment=environment, on_missing=missing_test.set
    )
    if isinstance(receipt, Err):
        _ = sys.stderr.write(f"INFRASTRUCTURE FAILURE: {receipt.error}\n")
        return 3
    return exit_status(receipt.value, missing_test=missing_test.is_set())
