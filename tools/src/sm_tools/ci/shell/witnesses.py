import os
import sys
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from os import process_cpu_count
from pathlib import Path
from typing import Annotated, Final, cast, final
lazy from collections.abc import Callable, Iterable, Iterator, Mapping, Sequence

import msgspec
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err
lazy from std.collections import OrderedSet

from sm_tools.ci.core.witnesses import (
    DESCRIPTION,
    NAME,
    NAME_ERROR,
    TEST_HELP,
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
SEVERITY: Final[FrozenList[Outcome]] = FrozenList(("incomplete", "failed"))
type WitnessName = Annotated[str, msgspec.Meta(pattern=rf"\A{NAME.pattern}\Z")]
type WitnessGroup = Annotated[list[WitnessName], msgspec.Meta(min_length=1)]
type WitnessGroups = Annotated[
    dict[str, WitnessGroup], msgspec.Meta(min_length=1)
]


@final
class Arguments:
    test: str | None = None


def witness_names(path: Path) -> FrozenList[str]:
    groups = read(
        path, schema=cast("type[dict[str, list[str]]]", WitnessGroups)
    )
    match required(
        FrozenList(name for group in groups.values() for name in group)
    ):
        case Err(error):
            message = f"{path}: {error}"
            raise ValueError(message)
        case names:
            return names.value


def libtest(
    binary: Path, *args: str, cwd: Path, environment: Mapping[str, str]
) -> process.Finished:
    return process.run((str(binary), *args), cwd=cwd, environment=environment)


@final
@record
class Ran:
    name: str
    outcome: Outcome
    lines: FrozenList[str]


@final
@record
class Witnesses:
    target: str
    log: Callable[[str], None]
    environment: Mapping[str, str]
    on_missing: Callable[[], None] = lambda: None

    def discover(self, binary: Path, *, verify: Path) -> FrozenOrderedSet[str]:
        listing = libtest(
            binary,
            "--list",
            inclusion(selected=bool(self.target)),
            cwd=verify,
            environment=self.environment,
        )
        if listing.status:
            raise ValueError(discovery_failure(listing.status))
        match available(listing.stdout.decode("utf-8", errors="replace")):
            case Err(error):
                raise ValueError(error)
            case listed:
                return listed.value

    def run_one(self, name: str, *, binary: Path, verify: Path) -> Ran:
        try:
            finished = libtest(
                binary,
                *single_test(
                    name, included=inclusion(selected=bool(self.target))
                ),
                cwd=verify,
                environment=self.environment,
            )
        except (OSError, ValueError) as error:
            return Ran(
                name=name,
                outcome="incomplete",
                lines=infrastructure_failure(error),
            )
        done = verdict_without_output(
            name,
            status=finished.status,
            stdout=finished.stdout.decode("utf-8", errors="replace"),
        )
        if isinstance(done, Err):
            return Ran(
                name=name,
                outcome="incomplete",
                lines=infrastructure_failure(done.error),
            )
        return Ran(
            name=name,
            outcome="passed" if done.value.passed else "failed",
            lines=done.value.lines,
        )

    def execute(
        self, binary: Path, *, verify: Path, scratch: Path, names: Sequence[str]
    ) -> JobResult:
        try:
            listed = self.discover(binary, verify=verify)
        except (OSError, ValueError) as error:
            self.log(f"INFRASTRUCTURE FAILURE: {error}")
            return JobResult(outcome="incomplete")

        absent = missing(names, tests=listed, selected=bool(self.target))
        if absent:
            self.on_missing()
            for line in absent:
                self.log(line)
            results = FrozenOrderedDict(
                unrun(name, listed=listed) for name in names
            )
        else:
            results = self.run_all(binary, verify=verify, names=names)

        output = scratch / "witnesses.toml"
        _ = output.write_text(detail(results), encoding="utf-8")
        return JobResult(
            outcome="failed" if absent else aggregate(results),
            receipts=FrozenList((output,)),
        )

    def run_all(
        self, binary: Path, *, verify: Path, names: Sequence[str]
    ) -> FrozenOrderedDict[str, Outcome]:
        with ThreadPoolExecutor(process_cpu_count()) as pool:
            results = FrozenOrderedDict(
                self.logged(
                    pool.map(
                        partial(self.run_one, binary=binary, verify=verify),
                        names,
                    )
                )
            )

        if "incomplete" not in results.values():
            self.log(
                passed(
                    FrozenList(
                        result == "passed" for result in results.values()
                    ),
                    selected=bool(self.target),
                )
            )
        return results

    def logged(self, ran: Iterable[Ran]) -> Iterator[tuple[str, Outcome]]:
        for each in ran:
            for line in each.lines:
                self.log(line)
            yield each.name, each.outcome

    def job(self, checkout: Path, *, package: str) -> Job:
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
            paths: Mapping[BuildRequest, Path], *, scratch: Path
        ) -> JobResult:
            match paths.get(request):
                case Path() as built:
                    return self.execute(
                        built, verify=verify, scratch=scratch, names=names
                    )
                case _:
                    raise KeyError(request)

        return Job(
            name="witnesses", builds=FrozenList((request,)), run=selected
        )


def unrun(name: str, *, listed: OrderedSet[str]) -> tuple[str, Outcome]:
    return name, "incomplete" if name in listed else "failed"


def infrastructure_failure(error: object) -> FrozenList[str]:
    return FrozenList((f"INFRASTRUCTURE FAILURE: {error}",))


def detail(results: Mapping[str, Outcome]) -> str:
    return "\n".join(
        line
        for name, result in results.items()
        for line in (
            "[[witness]]",
            f"name = {quote(name)}",
            f"outcome = {quote(result)}",
            "",
        )
    )


def aggregate(results: Mapping[str, Outcome]) -> Outcome:
    for outcome in SEVERITY:
        if outcome in results.values():
            return outcome
    return "passed"


def verify_package(environment: Mapping[str, str]) -> str:
    directory = ROOT / "crates/verify"
    packages = workspace_packages(
        ROOT, cargo=environment.get("CARGO") or "cargo"
    )
    match packages.get(directory):
        case str() as package:
            return package
        case _:
            raise KeyError(directory)


def job(
    checkout: Path,
    *,
    package: str,
    target: str,
    log: Callable[[str], None],
    environment: Mapping[str, str],
) -> Job:
    return Witnesses(target=target, log=log, environment=environment).job(
        checkout, package=package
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
            jobs=(selected.job(ROOT, package=verify),),
            root=ROOT,
            environment=environment,
        )
    except (
        OSError,
        TypeError,
        ValueError,
        KeyError,
        process.CommandError,
    ) as error:
        print(f"INFRASTRUCTURE FAILURE: {error}", file=sys.stderr)
        return 3
    return exit_status(receipt, missing_test=missing_test)
