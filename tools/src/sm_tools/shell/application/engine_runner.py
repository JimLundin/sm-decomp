from errno import EXDEV
from hashlib import sha256
from pathlib import Path, PurePosixPath
from shutil import copy2
from subprocess import CalledProcessError, CompletedProcess
from typing import Final, NotRequired, TypedDict, assert_never, final, override
lazy from collections.abc import Callable, Iterator

from std.codec import Json, JsonValue
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    OrderedMapping,
    OrderedSequence,
)
from std.record import error, record
from std.result import Err, Ok, catching

from sm_tools.core.engine_runner import (
    Artifact,
    BuildError,
    BuildGroup,
    BuildRequest,
    CargoPackageId,
    CargoTarget,
    Outcome,
    Receipt,
    Result,
    build_groups,
    executable,
    is_cargo_kind,
)
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    is_file,
    locked_file,
    read_bytes,
    resolved,
    temporary_directory,
    text_output,
)
from sm_tools.shell.application.process import output
from sm_tools.shell.application.repository.cargo_graph import (
    manifest_path,
    read_metadata,
)
from sm_tools.shell.application.timing import timer
lazy from sm_tools.shell.application.repository.cargo_graph import (
    CargoPackageRow,
)


def workspace_packages(
    checkout: Path,
    cargo: str = "cargo",
) -> OrderedMapping[Path, CargoPackageId]:
    command = (
        cargo,
        "metadata",
        "--locked",
        "--no-deps",
        "--format-version",
        "1",
    )
    finished = output(*command, cwd=checkout, check=True)
    metadata = read_metadata(finished.stdout.decode())
    packages = metadata.get("packages", FrozenList[CargoPackageRow]())
    return file_task(
        package_directories,
        packages,
    )


def package_directories(
    rows: OrderedSequence[CargoPackageRow],
) -> OrderedMapping[Path, CargoPackageId]:
    return FrozenOrderedDict.of_pairs(
        (resolved(manifest_path(row).parent), row.get("id")) for row in rows
    )


class CompilerSpan(TypedDict, extra_items=JsonValue):
    is_primary: bool
    file_name: PurePosixPath
    byte_start: NotRequired[int]
    line_start: NotRequired[int]


class Diagnostic(TypedDict, extra_items=JsonValue):
    level: str
    message: NotRequired[str]
    spans: NotRequired[FrozenList[CompilerSpan]]


class Profile(TypedDict, extra_items=JsonValue):
    test: bool


class CompilerTarget(TypedDict, extra_items=JsonValue):
    name: str
    kind: FrozenList[str]


class BuildRecord(TypedDict, extra_items=JsonValue):
    reason: str
    package_id: NotRequired[CargoPackageId]
    target: NotRequired[CompilerTarget]
    profile: NotRequired[Profile]
    executable: NotRequired[str | None]
    message: NotRequired[Diagnostic]


def diagnostic(row: Diagnostic) -> BuildError | None:
    description = row.get("message")
    if row.get("level") != "error" or description is None:
        return None
    for span in row.get("spans", ()):
        if span.get("is_primary"):
            return BuildError(
                message=description,
                file=span.get("file_name"),
                start=span.get("byte_start"),
                line=span.get("line_start"),
            )
    return BuildError(message=description)


def artifact(row: BuildRecord) -> Artifact | None:
    match row:
        case {
            "package_id": package,
            "executable": str() as path,
            "profile": {"test": test},
            "target": {"name": name, "kind": [kind]},
        } if is_cargo_kind(kind):
            return Artifact(
                target=CargoTarget(
                    package_id=package, name=name, kind=kind, test=test
                ),
                executable=path,
            )
        case _:
            return None


def messages(output: str) -> FrozenList[Artifact | BuildError]:
    return FrozenList.of(build_records(output))


def build_records(output: str) -> Iterator[Artifact | BuildError]:
    for line in output.splitlines():
        if not line.startswith("{"):
            continue
        row = decoded(Json(BuildRecord).parse(line), "cargo build")
        match row.get("reason"):
            case "compiler-artifact":
                if built := artifact(row):
                    yield built
            case "compiler-message":
                if (message := row.get("message")) and (
                    error := diagnostic(message)
                ):
                    yield error
            case _:
                pass


@final
@error
class ArtifactSelectionError(ValueError):
    reason: str

    @override
    def __str__(self) -> str:
        return self.reason


def reported_executable(
    checkout: Path,
    *,
    report: OrderedSequence[Artifact | BuildError],
    target: CargoTarget,
) -> Path:
    match selected := executable(report, target=target):
        case Ok(found):
            path = checkout / found
        case Err(unselected):
            message = f"cargo reported {unselected.found} executables for {unselected.target}"
            raise ArtifactSelectionError(reason=message)
        case _:
            assert_never(selected)
    if not is_file(path):
        message = f"reported executable for {target.name} is missing"
        raise ArtifactSelectionError(reason=message)
    return resolved(path)


@final
class CargoBuildError(CalledProcessError):
    cmd: FrozenList[str]

    def __init__(
        self,
        command: OrderedSequence[str],
        done: CompletedProcess[bytes],
        *,
        errors: OrderedSequence[BuildError],
    ) -> None:
        super().__init__(
            done.returncode, FrozenList.of(command), done.stdout, done.stderr
        )
        self.errors = FrozenList.of(errors)


def encoded_rustflags(
    flags: OrderedSequence[str] | None,
) -> FrozenList[tuple[str, str]]:
    if flags is None:
        return FrozenList()
    return FrozenList(("CARGO_ENCODED_RUSTFLAGS", "\x1f".join(flags)))


def build(
    group: BuildGroup,
    environment: OrderedMapping[str, str],
) -> OrderedMapping[CargoTarget, Path]:
    context = group.context
    checkout = Path(context.checkout)
    command = group.command()
    done = output(
        *command,
        cwd=checkout,
        env=FrozenOrderedDict(
            *environment.items(),
            *encoded_rustflags(context.rustflags),
        ),
    )
    report = messages(done.stdout.decode("utf-8", errors="replace"))
    if done.returncode:
        errors = FrozenList.of(
            row for row in report if isinstance(row, BuildError)
        )
        raise CargoBuildError(command, done, errors=errors)
    return FrozenOrderedDict.of_pairs(
        (target, reported_executable(checkout, report=report, target=target))
        for target in group.targets
    )


def snapshot(binary: Path, *, destination: Path) -> Path:
    file_task(destination.mkdir, parents=True)
    saved = destination / binary.name
    match linked := catching(OSError)(saved.hardlink_to)(binary):
        case Ok():
            return saved
        case Err(error):
            return copied(error, binary=binary, saved=saved)
        case _:
            assert_never(linked)


def copied(error: OSError, *, binary: Path, saved: Path) -> Path:
    if error.errno != EXDEV:
        raise error
    _ = file_task(copy2, binary, saved)
    return saved


def build_and_pin(
    group: BuildGroup,
    *,
    environment: OrderedMapping[str, str],
    scratch: Path,
) -> FrozenOrderedDict[CargoTarget, Path]:
    target_dir = Path(group.context.checkout) / group.context.target_dir
    ensure_directory(target_dir)
    output_lock = (
        ".engine-runner-verify.lock"
        if group.context.profile == "verify"
        else ".engine-runner.lock"
    )
    with (
        text_output(target_dir / output_lock, append=True) as lock,
        locked_file(lock),
    ):
        return FrozenOrderedDict.of_pairs(
            (
                target,
                file_task(snapshot, binary, destination=scratch / str(index)),
            )
            for index, (target, binary) in enumerate(
                build(group, environment=environment).items()
            )
        )


@final
@record
class JobResult:
    outcome: Outcome
    receipts: FrozenList[Path] = FrozenList()


@final
class Job:
    def __init__(
        self,
        *,
        name: str,
        builds: OrderedSequence[BuildRequest],
        run: Callable[[OrderedMapping[BuildRequest, Path], Path], JobResult],
    ) -> None:
        self.name: Final = name
        self.builds: Final = FrozenList.of(builds)
        self.run: Final = run


@final
class Selection:
    def __init__(
        self,
        *,
        revision: str,
        name: str,
        inputs: OrderedMapping[str, str],
        jobs: OrderedSequence[Job],
    ) -> None:
        self.revision: Final = revision
        self.name: Final = name
        self.inputs: Final = FrozenOrderedDict(source=inputs.items())
        self.jobs: Final = FrozenList.of(jobs)


def store_receipt(path: Path, *, details: Path) -> str:
    data = read_bytes(path)
    digest = sha256(data).hexdigest()
    file_task(details.mkdir, exist_ok=True)
    publish(details / f"{digest}.toml", data=data)
    return digest


def execute_job(
    job: Job,
    *,
    available: OrderedMapping[BuildRequest, Path],
    scratch: Path,
    details: Path,
    log: Callable[[str], None],
) -> Result:
    if any(request not in available for request in job.builds):
        return Result(name=job.name, outcome="incomplete")
    match outcome := run_job(
        job, available=available, scratch=scratch, details=details
    ):
        case Ok(result):
            return result
        case Err(error):
            log(f"{job.name}: {type(error).__name__}")
            return Result(name=job.name, outcome="failed")
        case _:
            assert_never(outcome)


@catching(Exception)
def run_job(
    job: Job,
    *,
    available: OrderedMapping[BuildRequest, Path],
    scratch: Path,
    details: Path,
) -> Result:
    file_task(scratch.mkdir)
    outcome = job.run(
        FrozenOrderedDict.of_pairs(
            (request, path)
            for request in job.builds
            if (path := available.get(request)) is not None
        ),
        scratch,
    )
    return Result(
        name=job.name,
        outcome=outcome.outcome,
        receipts=FrozenList.of(
            file_task(store_receipt, receipt, details=details)
            for receipt in outcome.receipts
        ),
    )


def inherited_flags(
    environment: OrderedMapping[str, str],
) -> Iterator[tuple[str, str]]:
    for name in ("CARGO_ENCODED_RUSTFLAGS", "RUSTFLAGS"):
        value = environment.get(name)
        if value is not None:
            yield name, value
            return
    yield from (
        (name, value)
        for name, value in sorted(environment.items())
        if name == "CARGO_BUILD_RUSTFLAGS"
        or (name.startswith("CARGO_TARGET_") and name.endswith("_RUSTFLAGS"))
    )


def report_build_failure(
    error: CargoBuildError,
    *,
    log: Callable[[str], None],
) -> None:
    for diagnostic in error.errors:
        if diagnostic.file is None:
            log("cargo compiler error without a primary span")
        else:
            log(
                f"cargo compiler error at {diagnostic.file}:{diagnostic.line or '?'}"
            )


type Built = tuple[FrozenOrderedDict[BuildRequest, Path], Result]


def build_selected(
    selection: Selection,
    *,
    scratch: Path,
    environment: OrderedMapping[str, str],
    log: Callable[[str], None],
) -> tuple[FrozenOrderedDict[BuildRequest, Path], FrozenList[Result]]:
    groups = build_groups(
        FrozenList.of(
            request for job in selection.jobs for request in job.builds
        )
    )
    flags = FrozenList.of(inherited_flags(environment))
    outcomes = FrozenList.of(
        build_group(
            group,
            name=group.identity(flags),
            scratch=scratch / str(index),
            environment=environment,
            log=log,
        )
        for index, group in enumerate(groups)
    )
    return (
        FrozenOrderedDict.of_pairs(
            pair for available, _ in outcomes for pair in available.items()
        ),
        FrozenList.of(result for _, result in outcomes),
    )


def build_group(
    group: BuildGroup,
    *,
    name: str,
    scratch: Path,
    environment: OrderedMapping[str, str],
    log: Callable[[str], None],
) -> Built:
    duration = timer()
    try:
        match pinned := catching(OSError, ValueError, CalledProcessError)(
            build_and_pin
        )(group, environment=environment, scratch=scratch):
            case Ok(built):
                pass
            case Err(error):
                return failed_build(error, name=name, log=log)
            case _:
                assert_never(pinned)
    finally:
        log(
            f"build {name} checkout={group.context.checkout} target={group.context.target_dir} seconds={duration():.3f}"
        )
    return (
        FrozenOrderedDict.of_pairs(
            (BuildRequest(context=group.context, target=target), path)
            for target, path in built.items()
        ),
        Result(name=name, outcome="passed"),
    )


def failed_build(
    error: OSError | ValueError | CalledProcessError,
    *,
    name: str,
    log: Callable[[str], None],
) -> Built:
    match error:
        case CargoBuildError():
            command = ", ".join(repr(argument) for argument in error.cmd)
            log(f"build {name}: command [{command}] exited {error.returncode}")
            report_build_failure(error, log=log)
        case _:
            log(f"build {name}: {error}")
    return FrozenOrderedDict(), Result(name=name, outcome="failed")


def publish(output: Path, data: bytes) -> None:
    with temporary_directory(
        parent=output.parent, prefix=".receipt-"
    ) as directory:
        pending = Path(directory) / output.name
        _ = file_task(pending.write_bytes, data)
        _ = file_task(pending.replace, output)


def run_selection(
    selection: Selection,
    *,
    output: Path,
    log: Callable[[str], None],
    environment: OrderedMapping[str, str],
) -> Receipt:
    details = output.with_name(f"{output.name}.details")
    with temporary_directory(prefix="engine-run-") as directory:
        scratch = Path(directory)
        available, builds = build_selected(
            selection,
            scratch=scratch / "builds",
            environment=environment,
            log=log,
        )
        jobs = FrozenList.of(
            execute_job(
                job,
                available=available,
                scratch=scratch / str(index),
                details=details,
                log=log,
            )
            for index, job in enumerate(selection.jobs)
        )
    receipt = Receipt(
        revision=selection.revision,
        selection=selection.name,
        inputs=selection.inputs,
        builds=builds,
        jobs=jobs,
    )
    data = receipt.toml().encode()
    file_task(publish, output, data=data)
    return receipt
