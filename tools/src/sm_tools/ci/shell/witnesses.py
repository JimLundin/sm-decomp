import argparse
import os
import sys
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from os import process_cpu_count
from pathlib import Path
from subprocess import CalledProcessError, CompletedProcess
from typing import Annotated, Final, cast, final
lazy from collections.abc import Callable, Mapping, Sequence

from pydantic import Field
from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
from std.result import Err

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
SEVERITY: FrozenList[Outcome] = FrozenList(("incomplete", "failed"))
WitnessName = Annotated[str, Field(pattern=rf"\A{NAME.pattern}\z")]
WitnessGroup = Annotated[list[WitnessName], Field(min_length=1)]
WitnessGroups = Annotated[dict[str, WitnessGroup], Field(min_length=1)]


@final
class Arguments(argparse.Namespace):
    test: str | None = None


def witness_names(path: Path) -> FrozenList[str]:
    groups = read(
        path, schema=cast("type[dict[str, list[str]]]", WitnessGroups)
    )
    found = required(
        FrozenList(name for group in groups.values() for name in group)
    )
    if isinstance(found, Err):
        message = f"{path}: {found.error}"
        raise ValueError(message)
    return found.value


def libtest(
    binary: Path, cwd: Path, *args: str, environment: Mapping[str, str]
) -> CompletedProcess[bytes]:
    return process.output(str(binary), *args, cwd=str(cwd), env=environment)


def witness_completion(name: str, status: int, *, stdout: str) -> Completion:
    found = verdict_without_output(name, status, stdout=stdout)
    if isinstance(found, Err):
        raise ValueError(found.error)
    return found.value


@final
@record
class Witnesses:
    target: str
    log: Callable[[str], None]
    environment: Mapping[str, str]
    on_missing: Callable[[], None] = lambda: None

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
        if isinstance(found, Err):
            raise ValueError(found.error)
        return found.value

    def run_one(
        self, name: str, *, binary: Path, verify: Path
    ) -> tuple[Outcome, FrozenList[str]]:
        try:
            finished = libtest(
                binary,
                verify,
                *single_test(name, inclusion(selected=bool(self.target))),
                environment=self.environment,
            )
            done = witness_completion(
                name,
                finished.returncode,
                stdout=finished.stdout.decode("utf-8", errors="replace"),
            )
        except (OSError, ValueError) as error:
            return "incomplete", FrozenList((
                f"INFRASTRUCTURE FAILURE: {error}",
            ))
        return ("passed" if done.passed else "failed"), done.lines

    def execute(
        self, binary: Path, verify: Path, *, scratch: Path, names: Sequence[str]
    ) -> JobResult:
        try:
            listed = self.discover(binary, verify)
        except (OSError, ValueError) as error:
            self.log(f"INFRASTRUCTURE FAILURE: {error}")
            return JobResult(outcome="incomplete")

        absent = missing(names, listed, selected=bool(self.target))
        if absent:
            self.on_missing()
            for line in absent:
                self.log(line)
            results: FrozenList[Outcome] = FrozenList(
                "incomplete" if name in listed else "failed" for name in names
            )
        else:
            results = self.run_all(binary, verify, names=names)

        output = scratch / "witnesses.toml"
        _ = output.write_text(detail(names, results), encoding="utf-8")
        return JobResult(
            outcome="failed" if absent else aggregate(results),
            receipts=FrozenList((output,)),
        )

    def run_all(
        self, binary: Path, verify: Path, *, names: Sequence[str]
    ) -> FrozenList[Outcome]:
        results: list[Outcome] = []
        with ThreadPoolExecutor(process_cpu_count()) as pool:
            for outcome, lines in pool.map(
                partial(self.run_one, binary=binary, verify=verify), names
            ):
                for line in lines:
                    self.log(line)
                results.append(outcome)

        if "incomplete" not in results:
            self.log(
                passed(
                    FrozenList(result == "passed" for result in results),
                    selected=bool(self.target),
                )
            )
        return FrozenList(results)

    def job(self, checkout: Path, package: str) -> Job:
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
            paths: Mapping[BuildRequest, Path], scratch: Path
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


def detail(names: Sequence[str], results: Sequence[Outcome]) -> str:
    return "\n".join(
        line
        for name, result in zip(names, results, strict=True)
        for line in (
            "[[witness]]",
            f"name = {quote(name)}",
            f"outcome = {quote(result)}",
            "",
        )
    )


def aggregate(results: Sequence[Outcome]) -> Outcome:
    for outcome in SEVERITY:
        if outcome in results:
            return outcome
    return "passed"


def verify_package(environment: Mapping[str, str]) -> str:
    directory = ROOT / "crates/verify"
    packages = workspace_packages(ROOT, environment.get("CARGO") or "cargo")
    match packages.get(directory):
        case str() as package:
            return package
        case _:
            raise KeyError(directory)


def job(
    checkout: Path,
    package: str,
    *,
    target: str,
    log: Callable[[str], None],
    environment: Mapping[str, str],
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


def run(args: Sequence[str]) -> int:
    parser = ArgumentParser(prog="run witnesses", description=DESCRIPTION)
    _ = parser.add_argument("test", nargs="?", help=TEST_HELP)
    target = parser.parse_args(args, namespace=Arguments()).test or ""
    if target and not NAME.fullmatch(target):
        parser.error(NAME_ERROR)
    missing_test = False

    def mark_missing() -> None:
        nonlocal missing_test
        missing_test = True

    environment = os.environ
    try:
        verify = verify_package(environment)
        selected = Witnesses(
            target=target,
            log=partial(print, flush=True),
            environment=environment,
            on_missing=mark_missing,
        )
        receipt = execute(
            f"witnesses {target}" if target else "witnesses",
            jobs=(selected.job(ROOT, verify),),
            root=ROOT,
            environment=environment,
        )
    except (
        OSError,
        TypeError,
        ValueError,
        KeyError,
        CalledProcessError,
    ) as error:
        print(f"INFRASTRUCTURE FAILURE: {error}", file=sys.stderr)
        return 3
    return exit_status(receipt, missing_test=missing_test)
