from errno import EXDEV
from fcntl import LOCK_EX, flock
from hashlib import sha256
from json import loads
from pathlib import Path
from shutil import copy2
from subprocess import CalledProcessError, CompletedProcess
from tempfile import TemporaryDirectory
from time import perf_counter
from typing import assert_never, cast, final, override
lazy from collections.abc import Callable, Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict
from std.record import error, record
from std.result import Err, Ok

from sm_tools.core.engine_runner import (
    Artifact,
    BuildError,
    BuildGroup,
    BuildRequest,
    CargoTarget,
    Outcome,
    Receipt,
    Result,
    build_groups,
    executable,
    is_cargo_kind,
)
from sm_tools.shell.process import output


def fields(value: object) -> Mapping[str, object]:
    return (
        cast("Mapping[str, object]", value)
        if isinstance(value, dict)
        else FrozenOrderedDict[str, object]()
    )


def elements(value: object) -> Sequence[object]:
    return cast("list[object]", value) if isinstance(value, list) else ()


def workspace_packages(
    checkout: Path, cargo: str = "cargo"
) -> FrozenOrderedDict[Path, str]:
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


def package_directory(value: object) -> tuple[Path, str]:
    package = fields(value)
    match (package.get("manifest_path"), package.get("id")):
        case str() as path, str() as identity:
            return Path(path).parent.resolve(), identity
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
        file=file if isinstance(file, str) else None,
        start=start if type(start) is int else None,
        line=line if type(line) is int else None,
    )


def artifact(row: Mapping[str, object]) -> Artifact | None:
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
                    package_id=package_id, name=name, kind=kind, test=test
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
    report: Sequence[Artifact | BuildError],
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
        command: Sequence[str],
        done: CompletedProcess[bytes],
        *,
        errors: Sequence[BuildError],
    ) -> None:
        super().__init__(
            done.returncode, FrozenList(command), done.stdout, done.stderr
        )
        self.errors = FrozenList(errors)


def encoded_rustflags(
    flags: Sequence[str] | None,
) -> FrozenList[tuple[str, str]]:
    if flags is None:
        return FrozenList()
    return FrozenList((("CARGO_ENCODED_RUSTFLAGS", "\x1f".join(flags)),))


def build(
    group: BuildGroup, environment: Mapping[str, str]
) -> FrozenOrderedDict[CargoTarget, Path]:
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
    destination.mkdir(parents=True)
    saved = destination / binary.name
    try:
        saved.hardlink_to(binary)
    except OSError as error:
        return copied(error, binary=binary, saved=saved)
    return saved


def copied(error: OSError, *, binary: Path, saved: Path) -> Path:
    if error.errno != EXDEV:
        raise error
    _ = copy2(binary, saved)
    return saved


def build_and_pin(
    group: BuildGroup, *, environment: Mapping[str, str], scratch: Path
) -> FrozenOrderedDict[CargoTarget, Path]:
    target_dir = Path(group.context.checkout, group.context.target_dir)
    target_dir.mkdir(parents=True, exist_ok=True)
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
@record
class Job:
    name: str
    builds: FrozenList[BuildRequest]
    run: Callable[[Mapping[BuildRequest, Path], Path], JobResult]


@final
@record
class Selection:
    revision: str
    name: str
    inputs: FrozenOrderedDict[str, str]
    jobs: FrozenList[Job]


def store_receipt(path: Path, *, details: Path) -> str:
    data = path.read_bytes()
    digest = sha256(data).hexdigest()
    details.mkdir(exist_ok=True)
    publish(details / f"{digest}.toml", data=data)
    return digest


def execute_job(
    job: Job,
    *,
    available: Mapping[BuildRequest, Path],
    scratch: Path,
    details: Path,
    log: Callable[[str], None],
) -> Result:
    if any(request not in available for request in job.builds):
        return Result(name=job.name, outcome="incomplete")
    try:
        scratch.mkdir()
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
    except Exception as error:
        log(f"{job.name}: {type(error).__name__}")
        return Result(name=job.name, outcome="failed")


def inherited_flags(
    environment: Mapping[str, str],
) -> FrozenList[tuple[str, str]]:
    for name in ("CARGO_ENCODED_RUSTFLAGS", "RUSTFLAGS"):
        value = environment.get(name)
        if value is not None:
            return FrozenList(((name, value),))
    return FrozenList(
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
    environment: Mapping[str, str],
    log: Callable[[str], None],
) -> tuple[FrozenOrderedDict[BuildRequest, Path], FrozenList[Result]]:
    groups = build_groups(
        FrozenList(request for job in selection.jobs for request in job.builds)
    )
    flags = inherited_flags(environment)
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
    environment: Mapping[str, str],
    log: Callable[[str], None],
) -> Built:
    started = perf_counter()
    try:
        built = build_and_pin(group, environment=environment, scratch=scratch)
    except (OSError, ValueError, CalledProcessError) as error:
        return failed_build(error, name=name, log=log)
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
    with TemporaryDirectory(dir=output.parent, prefix=".receipt-") as directory:
        pending = Path(directory) / output.name
        _ = pending.write_bytes(data)
        _ = pending.replace(output)


def run_selection(
    selection: Selection,
    *,
    output: Path,
    log: Callable[[str], None],
    environment: Mapping[str, str],
) -> Receipt:
    details = output.with_name(f"{output.name}.details")
    with TemporaryDirectory(prefix="engine-run-") as directory:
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
