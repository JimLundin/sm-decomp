from errno import EXDEV
from fcntl import LOCK_EX, flock
from hashlib import sha256
from json import loads
from pathlib import Path, PurePosixPath
from shutil import copy2
from subprocess import CalledProcessError, CompletedProcess
from time import perf_counter
from typing import Final, assert_never, cast, final, override
lazy from collections.abc import Callable, Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    OrderedMapping,
    ReadableMapping,
    ReadableSequence,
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
from sm_tools.shell.io import perform_io, temporary_directory
from sm_tools.shell.process import output


def fields(value: object) -> ReadableMapping[str, object]:
    return (
        cast("ReadableMapping[str, object]", value)
        if isinstance(value, dict)
        else FrozenOrderedDict[str, object]()
    )


def elements(value: object) -> ReadableSequence[object]:
    return cast("list[object]", value) if isinstance(value, list) else ()


def workspace_packages(
    checkout: Path, cargo: str = "cargo"
) -> OrderedMapping[Path, CargoPackageId]:
    command = (
        cargo,
        "metadata",
        "--locked",
        "--no-deps",
        "--format-version",
        "1",
    )
    finished = output(*command, cwd=str(checkout), check=True)
    metadata = fields(cast("object", loads(finished.stdout)))
    return FrozenOrderedDict(
        package_directory(value) for value in elements(metadata.get("packages"))
    )


def package_directory(value: object) -> tuple[Path, CargoPackageId]:
    package = fields(value)
    match (package.get("manifest_path"), package.get("id")):
        case str() as path, str() as identity:
            return Path(path).parent.resolve(), CargoPackageId(identity)
        case _:
            message = (
                "cargo metadata reported a package without its manifest or ID"
            )
            raise TypeError(message)


def diagnostic(value: object) -> BuildError | None:
    message = fields(value)
    description = message.get("message")
    if message.get("level") != "error" or not isinstance(description, str):
        return None
    no_span = FrozenOrderedDict[str, object]()
    span = next(
        (
            candidate
            for item in elements(message.get("spans"))
            if (candidate := fields(item)).get("is_primary") is True
        ),
        no_span,
    )
    file = span.get("file_name")
    start = span.get("byte_start")
    line = span.get("line_start")
    return BuildError(
        message=description,
        file=PurePosixPath(file) if isinstance(file, str) else None,
        start=start if type(start) is int else None,
        line=line if type(line) is int else None,
    )


def artifact(row: ReadableMapping[str, object]) -> Artifact | None:
    executable_path = row.get("executable")
    package_id = row.get("package_id")
    target = fields(row.get("target"))
    match (
        executable_path,
        package_id,
        target.get("name"),
        FrozenList(elements(target.get("kind"))),
        fields(row.get("profile")).get("test"),
    ):
        case (
            str(),
            str(),
            str() as name,
            (str() as kind,),
            bool() as test,
        ) if is_cargo_kind(kind):
            return Artifact(
                target=CargoTarget(
                    package_id=CargoPackageId(package_id),
                    name=name,
                    kind=kind,
                    test=test,
                ),
                executable=executable_path,
            )
        case _:
            return None


def messages(output: str) -> FrozenList[Artifact | BuildError]:
    return FrozenList(decoded(output))


def decoded(output: str) -> Iterator[Artifact | BuildError]:
    for line in output.splitlines():
        if not line.startswith("{"):
            continue
        row = fields(cast("object", loads(line)))
        match row.get("reason"):
            case "compiler-artifact":
                if built := artifact(row):
                    yield built
            case "compiler-message":
                if error := diagnostic(row.get("message")):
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
    report: ReadableSequence[Artifact | BuildError],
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
    if not path.is_file():
        message = f"reported executable for {target.name} is missing"
        raise ArtifactSelectionError(reason=message)
    return path.resolve()


@final
class CargoBuildError(CalledProcessError):
    cmd: FrozenList[str]

    def __init__(
        self,
        command: ReadableSequence[str],
        done: CompletedProcess[bytes],
        *,
        errors: ReadableSequence[BuildError],
    ) -> None:
        super().__init__(
            done.returncode, FrozenList(command), done.stdout, done.stderr
        )
        self.errors = FrozenList(errors)


def encoded_rustflags(
    flags: ReadableSequence[str] | None,
) -> FrozenList[tuple[str, str]]:
    if flags is None:
        return FrozenList()
    return FrozenList((("CARGO_ENCODED_RUSTFLAGS", "\x1f".join(flags)),))


def build(
    group: BuildGroup, environment: ReadableMapping[str, str]
) -> OrderedMapping[CargoTarget, Path]:
    context = group.context
    checkout = Path(context.checkout)
    command = group.command()
    done = output(
        *command,
        cwd=str(checkout),
        env=FrozenOrderedDict((
            *environment.items(),
            *encoded_rustflags(context.rustflags),
        )),
    )
    report = messages(done.stdout.decode("utf-8", errors="replace"))
    if done.returncode:
        errors = FrozenList(
            row for row in report if isinstance(row, BuildError)
        )
        raise CargoBuildError(command, done, errors=errors)
    return FrozenOrderedDict(
        (target, reported_executable(checkout, report=report, target=target))
        for target in group.targets
    )


def snapshot(binary: Path, *, destination: Path) -> Path:
    perform_io(destination.mkdir, parents=True)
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
    _ = perform_io(copy2, binary, saved)
    return saved


def build_and_pin(
    group: BuildGroup, *, environment: ReadableMapping[str, str], scratch: Path
) -> FrozenOrderedDict[CargoTarget, Path]:
    target_dir = Path(group.context.checkout, group.context.target_dir)
    perform_io(target_dir.mkdir, parents=True, exist_ok=True)
    with (target_dir / ".engine-runner.lock").open(
        "a", encoding="utf-8"
    ) as lock:
        flock(lock, LOCK_EX)
        return FrozenOrderedDict(
            (target, snapshot(binary, destination=scratch / str(index)))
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
        builds: ReadableSequence[BuildRequest],
        run: Callable[[ReadableMapping[BuildRequest, Path], Path], JobResult],
    ) -> None:
        self.name: Final = name
        self.builds: Final = FrozenList(builds)
        self.run: Final = run


@final
class Selection:
    def __init__(
        self,
        *,
        revision: str,
        name: str,
        inputs: ReadableMapping[str, str],
        jobs: ReadableSequence[Job],
    ) -> None:
        self.revision: Final = revision
        self.name: Final = name
        self.inputs: Final = FrozenOrderedDict(inputs.items())
        self.jobs: Final = FrozenList(jobs)


def store_receipt(path: Path, *, details: Path) -> str:
    data = perform_io(path.read_bytes)
    digest = sha256(data).hexdigest()
    perform_io(details.mkdir, exist_ok=True)
    publish(details / f"{digest}.toml", data=data)
    return digest


def execute_job(
    job: Job,
    *,
    available: ReadableMapping[BuildRequest, Path],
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
    available: ReadableMapping[BuildRequest, Path],
    scratch: Path,
    details: Path,
) -> Result:
    perform_io(scratch.mkdir)
    outcome = job.run(
        FrozenOrderedDict(
            (request, path)
            for request in job.builds
            if (path := available.get(request)) is not None
        ),
        scratch,
    )
    return Result(
        name=job.name,
        outcome=outcome.outcome,
        receipts=FrozenList(
            store_receipt(receipt, details=details)
            for receipt in outcome.receipts
        ),
    )


def inherited_flags(
    environment: ReadableMapping[str, str],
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
    error: CargoBuildError, *, log: Callable[[str], None]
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
    environment: ReadableMapping[str, str],
    log: Callable[[str], None],
) -> tuple[FrozenOrderedDict[BuildRequest, Path], FrozenList[Result]]:
    groups = build_groups(
        FrozenList(request for job in selection.jobs for request in job.builds)
    )
    flags = FrozenList(inherited_flags(environment))
    outcomes = FrozenList(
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
        FrozenOrderedDict(
            pair for available, _ in outcomes for pair in available.items()
        ),
        FrozenList(result for _, result in outcomes),
    )


def build_group(
    group: BuildGroup,
    *,
    name: str,
    scratch: Path,
    environment: ReadableMapping[str, str],
    log: Callable[[str], None],
) -> Built:
    started = perf_counter()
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
            f"build {name} checkout={group.context.checkout} target={group.context.target_dir} seconds={perf_counter() - started:.3f}"
        )
    return (
        FrozenOrderedDict(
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
    if isinstance(error, CargoBuildError):
        command = ", ".join(repr(argument) for argument in error.cmd)
        log(f"build {name}: command [{command}] exited {error.returncode}")
        report_build_failure(error, log=log)
    else:
        log(f"build {name}: {error}")
    return FrozenOrderedDict(), Result(name=name, outcome="failed")


def publish(output: Path, data: bytes) -> None:
    with temporary_directory(
        parent=output.parent, prefix=".receipt-"
    ) as directory:
        pending = Path(directory) / output.name
        _ = pending.write_bytes(data)
        _ = pending.replace(output)


def run_selection(
    selection: Selection,
    *,
    output: Path,
    log: Callable[[str], None],
    environment: ReadableMapping[str, str],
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
        jobs = FrozenList(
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
    publish(output, data=receipt.toml().encode())
    return receipt
