import sys
from concurrent.futures import ThreadPoolExecutor
from contextlib import nullcontext
from functools import partial
from os import environ, process_cpu_count
from pathlib import Path
from subprocess import CalledProcessError, CompletedProcess
from threading import Event
from typing import Annotated, Final, final
lazy from collections.abc import Callable

import standards_cli.arguments
from standards_cli.schema import Positional
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, catching
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.witnesses import (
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
from sm_tools.shell.application import process
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.engine_runner import (
    Job,
    JobResult,
    workspace_packages,
)
from sm_tools.shell.application.io import write_text
from sm_tools.shell.application.repository_data import read
from sm_tools.shell.interfaces.console import measured
from sm_tools.shell.interfaces.run_context import execute

POWER_ON_RESTORE: Final = (
    "replay::played::tests::every_any_power_on_cut_resumes"
)
MANIFEST: Final = "required-witnesses.toml"
SEVERITY: Final = FrozenList[Outcome]("incomplete", "failed")


@final
@record
class Arguments:
    test: Annotated[str | None, Positional(text=TEST_HELP)] = None


def witness_names(path: Path) -> FrozenList[str]:
    groups = read(path, schema=dict[str, FrozenList[str]])
    if not groups or any(
        not group or any(not NAME.fullmatch(name) for name in group)
        for group in groups.values()
    ):
        message = f"{path}: expected nonempty groups of fully qualified tests"
        raise ValueError(message)
    match found := required(
        FrozenList.of(name for group in groups.values() for name in group)
    ):
        case Ok():
            return found.value
        case _:
            message = f"{path}: {found.error}"
            raise ValueError(message)


def libtest(
    binary: Path,
    cwd: Path,
    *args: str,
    environment: OrderedMapping[str, str],
) -> CompletedProcess[bytes]:
    return process.output(str(binary), *args, cwd=cwd, env=environment)


def witness_completion(name: str, status: int, *, stdout: str) -> Completion:
    match found := verdict_without_output(name, status, stdout=stdout):
        case Ok():
            return found.value
        case _:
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
        environment: OrderedMapping[str, str],
        on_missing: Callable[[], None] = ignore_missing,
    ) -> None:
        self.target = target
        self.log = log
        self.environment = environment
        self.on_missing = on_missing

    def discover(self, binary: Path, verify: Path) -> FrozenOrderedSet[str]:
        selection = inclusion(selected=bool(self.target))
        listing = libtest(
            binary,
            verify,
            "--list",
            selection,
            environment=self.environment,
        )
        if listing.returncode:
            raise ValueError(discovery_failure(listing.returncode))
        match found := available(
            listing.stdout.decode("utf-8", errors="replace")
        ):
            case Ok():
                return found.value
            case _:
                raise ValueError(found.error)

    @catching(OSError, ValueError)
    def complete_one(
        self,
        name: str,
        *,
        binary: Path,
        verify: Path,
    ) -> Completion:
        selection = inclusion(selected=bool(self.target))
        with (
            measured(f"witness {name}")
            if name == POWER_ON_RESTORE
            else nullcontext()
        ):
            finished = libtest(
                binary,
                verify,
                *single_test(name, selection),
                environment=self.environment,
            )
        return witness_completion(
            name,
            finished.returncode,
            stdout=finished.stdout.decode("utf-8", errors="replace"),
        )

    def run_one(
        self,
        name: str,
        *,
        binary: Path,
        verify: Path,
    ) -> WitnessResult:
        match completed := self.complete_one(
            name, binary=binary, verify=verify
        ):
            case Err():
                return WitnessResult(
                    name=name,
                    outcome="incomplete",
                    lines=FrozenList(
                        f"INFRASTRUCTURE FAILURE: {completed.error}"
                    ),
                )
            case _:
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
        names: OrderedSequence[str],
    ) -> JobResult:
        match discovery := catching(OSError, ValueError)(self.discover)(
            binary, verify
        ):
            case Err():
                self.log(f"INFRASTRUCTURE FAILURE: {discovery.error}")
                return JobResult(outcome="incomplete")
            case _:
                listed = discovery.value

        absent = missing(names, listed, selected=bool(self.target))
        if absent:
            self.on_missing()
            for line in absent:
                self.log(line)
        results = (
            FrozenList.of(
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
        write_text(output, detail(results))
        return JobResult(
            outcome="failed"
            if absent
            else aggregate(FrozenList.of(result.outcome for result in results)),
            receipts=FrozenList(output),
        )

    def reported(self, result: WitnessResult) -> WitnessResult:
        for line in result.lines:
            self.log(line)
        return result

    def run_all(
        self,
        binary: Path,
        verify: Path,
        *,
        names: OrderedSequence[str],
    ) -> FrozenList[WitnessResult]:
        with ThreadPoolExecutor(process_cpu_count()) as pool:
            jobs = pool.map(
                partial(self.run_one, binary=binary, verify=verify),
                names,
            )
            results = FrozenList.of(
                map(
                    self.reported,
                    jobs,
                )
            )

        if all(result.outcome != "incomplete" for result in results):
            summary = passed(
                FrozenList.of(result.outcome == "passed" for result in results),
                selected=bool(self.target),
            )
            self.log(summary)
        return results

    def job(self, checkout: Path, package: CargoPackageId) -> Job:
        verify = checkout / "crates/verify"
        names = (
            FrozenList(self.target)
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
            paths: OrderedMapping[BuildRequest, Path],
            scratch: Path,
        ) -> JobResult:
            match paths.get(request):
                case Path() as built:
                    return self.execute(
                        built, verify, scratch=scratch, names=names
                    )
                case _:
                    raise KeyError(request)

        return Job(
            name="witnesses",
            builds=FrozenList(request),
            run=selected,
        )


def detail(results: OrderedSequence[WitnessResult]) -> str:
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


def aggregate(results: OrderedSequence[Outcome]) -> Outcome:
    for outcome in SEVERITY:
        if outcome in results:
            return outcome
    return "passed"


def verify_package(environment: OrderedMapping[str, str]) -> CargoPackageId:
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
    environment: OrderedMapping[str, str],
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
    environment: OrderedMapping[str, str],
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
        jobs=FrozenList(selected.job(ROOT, verify)),
        root=ROOT,
        environment=environment,
    )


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
    parser = standards_cli.arguments.build(
        Arguments, program="run witnesses", description=DESCRIPTION
    )
    arguments = parser.parse(args)
    target = arguments.test or ""
    if target and not NAME.fullmatch(target):
        parser.program.error(NAME_ERROR)
    missing_test = Event()

    match receipt := witness_receipt(
        target, environment=inherited, on_missing=missing_test.set
    ):
        case Err():
            _ = sys.stderr.write(f"INFRASTRUCTURE FAILURE: {receipt.error}\n")
            return 3
        case _:
            return exit_status(
                receipt.value, missing_test=missing_test.is_set()
            )
