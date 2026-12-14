import errno
import fcntl
import hashlib
import json
import shutil
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import cast, override
lazy from collections.abc import Callable, Mapping, Sequence

from checks.runtime import process
from checks.runtime.process import CalledProcessError, CompletedProcess
from std.collections import FrozenList, FrozenOrderedDict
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
)


def fields(value: object) -> Mapping[str, object]:
    return cast("dict[str, object]", value) if isinstance(value, dict) else {}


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
    finished = process.output(*command, cwd=str(checkout), check=True)
    metadata = fields(cast("object", json.loads(finished.stdout)))
    return FrozenOrderedDict(
        package_directory(value) for value in elements(metadata.get("packages"))
    )


def package_directory(value: object) -> tuple[Path, str]:
    package = fields(value)
    match package.get("manifest_path"), package.get("id"):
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
    no_span: Mapping[str, object] = {}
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
        description,
        file if isinstance(file, str) else None,
        start if type(start) is int else None,
        line if type(line) is int else None,
    )


def artifact(row: Mapping[str, object]) -> Artifact | None:
    executable_path = row.get("executable")
    package_id = row.get("package_id")
    target = fields(row.get("target"))
    match (
        executable_path,
        package_id,
        target.get("name"),
        tuple(elements(target.get("kind"))),
        fields(row.get("profile")).get("test"),
    ):
        case (str(), str(), str() as name, (str() as kind,), bool() as test):
            return Artifact(
                CargoTarget(package_id, name, kind, test=test), executable_path
            )
        case _:
            return None


def messages(output: str) -> FrozenList[Artifact | BuildError]:
    decoded: list[Artifact | BuildError] = []
    for line in output.splitlines():
        if not line.startswith("{"):
            continue
        row = fields(cast("object", json.loads(line)))
        match row.get("reason"):
            case "compiler-artifact":
                if built := artifact(row):
                    decoded.append(built)
            case "compiler-message":
                if error := diagnostic(row.get("message")):
                    decoded.append(error)
            case _:
                pass
    return FrozenList(decoded)


class ArtifactSelectionError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def reported_executable(
    checkout: Path, report: Sequence[Artifact | BuildError], target: CargoTarget
) -> Path:
    match executable(report, target):
        case Ok(found):
            path = checkout / found
        case Err(unselected):
            message = f"cargo reported {unselected.found} executables for {unselected.target}"
            raise ArtifactSelectionError(message)
    if not path.is_file():
        message = f"reported executable for {target.name} is missing"
        raise ArtifactSelectionError(message)
    return path.resolve()


class CargoBuildError(CalledProcessError):
    cmd: FrozenList[str]

    def __init__(
        self,
        command: Sequence[str],
        done: CompletedProcess[bytes],
        errors: FrozenList[BuildError],
    ) -> None:
        super().__init__(
            done.returncode, FrozenList(command), done.stdout, done.stderr
        )
        self.errors: FrozenList[BuildError] = errors

    @override
    def __str__(self) -> str:
        return f"command {list(self.cmd)} exited {self.returncode}"


def encoded_rustflags(
    flags: Sequence[str] | None,
) -> FrozenList[tuple[str, str]]:
    if flags is None:
        return FrozenList()
    return FrozenList((("CARGO_ENCODED_RUSTFLAGS", "\x1f".join(flags)),))


def build(
    group: BuildGroup, environment: Mapping[str, str]
) -> FrozenList[Path]:
    context = group.context
    checkout = Path(context.checkout)
    command = group.command()
    done = process.output(
        *command,
        cwd=str(checkout),
        env=dict((*environment.items(), *encoded_rustflags(context.rustflags))),
    )
    report = messages(done.stdout.decode("utf-8", errors="replace"))
    if done.returncode:
        errors = FrozenList(
            row for row in report if isinstance(row, BuildError)
        )
        raise CargoBuildError(command, done, errors)
    return FrozenList(
        reported_executable(checkout, report, target)
        for target in group.targets
    )


def snapshot(binary: Path, destination: Path) -> Path:
    destination.mkdir(parents=True)
    saved = destination / binary.name
    try:
        saved.hardlink_to(binary)
    except OSError as error:
        if error.errno != errno.EXDEV:
            raise
        _ = shutil.copy2(binary, saved)
    return saved


def build_and_pin(
    group: BuildGroup, environment: Mapping[str, str], scratch: Path
) -> FrozenList[Path]:
    target_dir = Path(group.context.checkout, group.context.target_dir)
    target_dir.mkdir(parents=True, exist_ok=True)
    with (target_dir / ".engine-runner.lock").open(
        "a", encoding="utf-8"
    ) as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        return FrozenList(
            snapshot(binary, scratch / str(index))
            for index, binary in enumerate(build(group, environment))
        )


@dataclass(frozen=True, slots=True)
class JobResult:
    outcome: Outcome
    receipts: FrozenList[Path] = field(default_factory=FrozenList)


@dataclass(frozen=True, slots=True)
class Job:
    name: str
    builds: FrozenList[BuildRequest]
    run: Callable[[Mapping[BuildRequest, Path], Path], JobResult]


@dataclass(frozen=True, slots=True)
class Selection:
    revision: str
    name: str
    inputs: FrozenOrderedDict[str, str]
    jobs: FrozenList[Job]


def store_receipt(path: Path, details: Path) -> str:
    data = path.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    details.mkdir(exist_ok=True)
    publish(details / f"{digest}.toml", data)
    return digest


def execute_job(
    job: Job,
    available: Mapping[BuildRequest, Path],
    scratch: Path,
    details: Path,
    log: Callable[[str], None],
) -> Result:
    if any(request not in available for request in job.builds):
        return Result(job.name, "incomplete")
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
            job.name,
            outcome.outcome,
            FrozenList(
                store_receipt(receipt, details) for receipt in outcome.receipts
            ),
        )
    except Exception as error:
        log(f"{job.name}: {type(error).__name__}")
        return Result(job.name, "failed")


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
    error: CargoBuildError, log: Callable[[str], None]
) -> None:
    for diagnostic in error.errors:
        if diagnostic.file is None:
            log("cargo compiler error without a primary span")
        else:
            log(
                f"cargo compiler error at {diagnostic.file}:{diagnostic.line or '?'}"
            )


def build_selected(
    selection: Selection,
    scratch: Path,
    environment: Mapping[str, str],
    log: Callable[[str], None],
) -> tuple[FrozenOrderedDict[BuildRequest, Path], FrozenList[Result]]:
    available: FrozenOrderedDict[BuildRequest, Path] = FrozenOrderedDict()
    results: list[Result] = []
    groups = build_groups(
        FrozenList(request for job in selection.jobs for request in job.builds)
    )
    flags = inherited_flags(environment)
    for index, group in enumerate(groups):
        name = group.identity(flags)
        started = time.perf_counter()
        try:
            built = build_and_pin(group, environment, scratch / str(index))
        except (OSError, ValueError, CalledProcessError) as error:
            log(f"build {name}: {error}")
            if isinstance(error, CargoBuildError):
                report_build_failure(error, log)
            results.append(Result(name, "failed"))
            continue
        finally:
            log(
                f"build {name} checkout={group.context.checkout} target={group.context.target_dir} seconds={time.perf_counter() - started:.3f}"
            )
        available |= FrozenOrderedDict(
            (BuildRequest(group.context, target), path)
            for target, path in zip(group.targets, built, strict=True)
        )
        results.append(Result(name, "passed"))
    return available, FrozenList(results)


def publish(output: Path, data: bytes) -> None:
    with tempfile.TemporaryDirectory(
        dir=output.parent, prefix=".receipt-"
    ) as directory:
        pending = Path(directory) / output.name
        _ = pending.write_bytes(data)
        _ = pending.replace(output)


def run_selection(
    selection: Selection,
    output: Path,
    log: Callable[[str], None],
    *,
    environment: Mapping[str, str],
) -> Receipt:
    details = output.with_name(f"{output.name}.details")
    with tempfile.TemporaryDirectory(prefix="engine-run-") as directory:
        scratch = Path(directory)
        available, builds = build_selected(
            selection, scratch / "builds", environment, log
        )
        jobs = FrozenList(
            execute_job(job, available, scratch / str(index), details, log)
            for index, job in enumerate(selection.jobs)
        )
    receipt = Receipt(
        selection.revision, selection.name, selection.inputs, builds, jobs
    )
    publish(output, receipt.toml().encode())
    return receipt
