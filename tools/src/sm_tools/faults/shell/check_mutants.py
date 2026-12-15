import re
import sys
from argparse import ArgumentParser
from collections.abc import (
    Callable,
    Generator,
    Iterable,
    Iterator,
    Mapping,
    Sequence,
)
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from fcntl import LOCK_EX, flock
from functools import partial
from json import dumps
from os import environ, fsdecode, sched_getaffinity, walk
from pathlib import Path, PurePosixPath
from signal import SIGABRT, SIGBUS, SIGFPE, SIGILL, SIGSEGV
from time import perf_counter
from typing import Annotated, Final, Protocol, final

from pydantic import Field
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import closed_record, decoded_toml
from std.record import record
from std.result import Ok, Result
lazy from std.schema import TomlValue

from sm_tools.ci.shell.replay_data import check_cache, supplied
from sm_tools.core.engine_runner import BuildError, CargoTarget, failed_line
from sm_tools.faults.core.check_mutants import (
    ADAPTERS,
    BASELINE,
    BEHAVIOURS,
    DOMAINS,
    INDEX,
    MANIFEST,
    OWNER_FOLDERS,
    PLAYED,
    RUST_PANIC,
    SELECTABLE,
    Coverage,
    Fault,
    Logged,
    Manifest,
    Receipt,
    Replay,
    baseline_verdict,
    catalogue_rules,
    check_inputs,
    coverage,
    fault_verdict,
    manifest,
    owned_source,
    replay_command,
    rule_coverage,
    source_path,
    timing,
    validate_anchors,
    validate_coverage,
)
from sm_tools.faults.core.selectable_faults import (
    check_selector_dependencies,
    instrumented_files,
    named_error,
    selectable_sources,
    source_bytes,
)
from sm_tools.repository.core import rust
from sm_tools.repository.core.cargo_graph import closure
from sm_tools.repository.shell.inventory import graph
from sm_tools.shell import repository_data
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.decoding import decoded
from sm_tools.shell.engine_runner import (
    CargoBuildError,
    messages,
    reported_executable,
    workspace_packages,
)
from sm_tools.shell.process import output
lazy from sm_tools.repository.core.cargo_graph import Resolved

REPLAY_PACKAGES: Final = FrozenOrderedSet(("verify",))
REPLAY_EDGES: Final = FrozenOrderedSet(("normal", "build"))
REPLAY_CRASH_SIGNALS: Final = (SIGSEGV, SIGABRT, SIGILL, SIGBUS, SIGFPE)
CRASHES: Final = FrozenList((
    RUST_PANIC,
    *(-number for number in REPLAY_CRASH_SIGNALS),
))
SELECTOR_VARIABLES: Final = ("GAMMA_ACTIVE", "GAMMA_REACH")
REPLAY_SOURCES: Final = ("SM_ROM", "SM_CACHE", "SM_AUDIO_NATIVE")
RECEIPT_PREFIXES: Final = ("format = 1", "replay: format = 1")
PASSED: Final = FrozenOrderedDict({"status": "pass"})

type Listing = Callable[[Path], FrozenOrderedSet[Path]]


type Named = Annotated[str, Field(min_length=1)]


@final
@closed_record
@record
class FaultRow:
    name: Named
    responsibility: str
    file: str
    before: str
    after: str
    case: str
    rule: str | None = None


@final
@record
class FaultDocument:
    fault: Annotated[Sequence[FaultRow], Field(min_length=1)]
    runtime_callers: Mapping[
        str, Annotated[Sequence[Named], Field(min_length=1)]
    ] = FrozenOrderedDict[str, Sequence[str]]()


@final
@record
class ReplayOutcome:
    status: str


@final
@record
class ReplayCaseRow:
    id: str
    outcome: ReplayOutcome


@final
@record
class ReplayReceipt:
    format: int
    cases: Annotated[Sequence[ReplayCaseRow], Field(min_length=1, max_length=1)]


@final
@record
class RawReceipt:
    cases: Sequence[Mapping[str, TomlValue]]


PLAYED_STATUS: Final = re.compile(r"(?: stop=At\(|^replay: played: )(\w+) ")
WORD_START: Final = re.compile(r"(?<!^)(?=[A-Z])")


def settled[T](found: Result[T, ValueError]) -> T:
    match found:
        case Ok(value):
            return value
        case _:
            raise found.error


def shown(line: str) -> None:
    _ = sys.stdout.write(f"{line}\n")
    _ = sys.stdout.flush()


def fault_manifest(source: str) -> Manifest:
    try:
        data = decoded(decoded_toml(source, schema=FaultDocument), MANIFEST)
        roster = FrozenList(
            Fault(
                name=row.name,
                responsibility=row.responsibility,
                file=row.file,
                before=row.before,
                after=row.after,
                case=row.case,
                rule=row.rule,
            )
            for row in data.fault
        )
        callers = FrozenOrderedDict(
            (path, FrozenList(names))
            for path, names in data.runtime_callers.items()
        )
        return settled(manifest(roster, callers=callers))
    except ValueError as error:
        message = f"{MANIFEST}: {error}"
        raise ValueError(message) from error


def receipt_of(observed: Mapping[str, object], *, status: str) -> Receipt:
    return Receipt(
        canonical=dumps(
            observed, sort_keys=True, separators=(",", ":"), default=dict
        ),
        status=status,
        passed=observed.get("outcome") == PASSED,
    )


def played_status(line: str) -> str:
    if " stop=End " in line:
        return "pass"
    if found := PLAYED_STATUS.search(line):
        return WORD_START.sub("-", found[1]).lower()
    return "other"


def played_receipt(output: str, *, case: str) -> Receipt | None:
    _, row, start, _ = case.split()
    lines = FrozenList(
        line
        for line in output.splitlines()
        if line.startswith((
            f"PLAYED_ALONE row={row} start={start} ",
            "replay: played: ",
        ))
    )
    if len(lines) != 1:
        return None
    [line] = lines
    status = played_status(line)
    return receipt_of(
        FrozenOrderedDict({
            "id": case,
            "report": line,
            "outcome": FrozenOrderedDict({"status": status}),
        }),
        status=status,
    )


def receipt_at(output: str, *, prefix: str, case: str) -> Receipt | None:
    start = output.find(prefix)
    if start < 0:
        return None
    text = output[start:].removeprefix("replay: ")
    match (
        decoded_toml(text, schema=ReplayReceipt),
        decoded_toml(text, schema=RawReceipt),
    ):
        case (
            Ok(ReplayReceipt(format=1, cases=[observed])),
            Ok(RawReceipt(cases=[raw])),
        ) if observed.id == case:
            return receipt_of(raw, status=observed.outcome.status)
        case _:
            return None


def receipt(output: str, *, case: str) -> Receipt | None:
    if case.startswith(PLAYED):
        return played_receipt(output, case=case)
    return next(
        (
            found
            for prefix in RECEIPT_PREFIXES
            if (found := receipt_at(output, prefix=prefix, case=case))
        ),
        None,
    )


@final
class Arguments:
    command: str | None = None
    logs: Sequence[Path] = ()


def tracked_inputs(root: Path) -> FrozenOrderedSet[Path]:
    listed = output(
        "git",
        "-C",
        str(root),
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
    )
    listed.check_returncode()
    return FrozenOrderedSet(
        root / fsdecode(name) for name in listed.stdout.split(b"\0") if name
    )


def scratch_files(tree: Path) -> FrozenOrderedSet[Path]:
    return FrozenOrderedSet(
        Path(directory, name)
        for directory, _, names in walk(tree)
        for name in names
    )


def file_bytes(path: Path) -> bytes | None:
    return path.read_bytes() if path.exists() else None


@final
@record
class FrozenInputs:
    files: FrozenOrderedDict[Path, bytes | None]
    listing: Listing = tracked_inputs

    def check(self, root: Path) -> str:
        started = perf_counter()
        current = FrozenOrderedDict(
            (path, file_bytes(path)) for path in self.files
        )
        settled(
            check_inputs(self.files, listed=self.listing(root), current=current)
        )
        return timing("input-check", seconds=perf_counter() - started)


def capture(root: Path, *, listing: Listing = tracked_inputs) -> FrozenInputs:
    return FrozenInputs(
        files=FrozenOrderedDict(
            (path, file_bytes(path)) for path in listing(root)
        ),
        listing=listing,
    )


def inherited(environment: Mapping[str, str] | None) -> Mapping[str, str]:
    if environment is None:
        return environ
    return environment


def build_executable(
    root: Path,
    *,
    target: Path,
    faults: Sequence[Fault] = (),
    environment: Mapping[str, str] | None = None,
) -> Path:
    cargo = inherited(environment).get("CARGO", "cargo")
    started = perf_counter()
    command = (
        cargo,
        "build",
        "--locked",
        "--profile",
        "verify",
        "-p",
        "verify",
        "--bin",
        "replay",
        "--message-format=json",
        "--config",
        "build.rustflags = ['--cap-lints=warn']",
        "--target-dir",
        str(target),
    )
    built = output(*command, cwd=str(root), env=environment)
    elapsed = perf_counter() - started
    shown(timing("compilation", seconds=elapsed))
    report = messages(built.stdout.decode("utf-8", errors="replace"))
    if built.returncode:
        errors = FrozenList(
            row for row in report if isinstance(row, BuildError)
        )
        sources = FrozenOrderedDict(
            (error.file, (root / error.file).read_bytes())
            for error in errors
            if error.file and (root / error.file).is_file()
        )
        _ = sys.stderr.writelines(
            f"{named_error(error, sources=sources, faults=faults)}\n"
            for error in errors
        )
        raise CargoBuildError(command, built, errors=errors)
    packages = workspace_packages(root, cargo)
    match packages.get(root.resolve() / "crates/verify"):
        case str() as verify:
            requested = CargoTarget(
                package_id=verify, name="replay", kind="bin", test=False
            )
        case _:
            message = "the workspace has no verify package"
            raise ValueError(message)
    return reported_executable(root, report=report, target=requested)


def replay_result(
    status: int, *, output: str, case: str, seconds: float
) -> Replay:
    return Replay(
        status=status, receipt=receipt(output, case=case), seconds=seconds
    )


def run_case(
    root: Path, *, case: str, executable: Path, environment: Mapping[str, str]
) -> Replay:
    command = replay_command(
        case, executable=str(executable), environment=environment
    )
    started = perf_counter()
    done = output(*command, cwd=str(root), env=environment)
    observed = done.stderr if done.returncode else done.stdout
    return replay_result(
        done.returncode,
        output=observed.decode("utf-8", errors="replace"),
        case=case,
        seconds=perf_counter() - started,
    )


def described(package: Resolved) -> str:
    folder = f" ({package.path})" if package.path is not None else ""
    features = ",".join(package.features)
    return f"{package.name} v{package.version}{folder} [{features}]"


def replay_dependencies(tree: Path, *, locked: bool) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        map(
            described,
            closure(
                graph(tree, locked=locked),
                names=REPLAY_PACKAGES,
                kinds=REPLAY_EDGES,
            ),
        )
    )


def coverage_inputs(root: Path) -> Coverage:
    return coverage(
        repository_data.index(root / INDEX),
        baseline=repository_data.baseline(root / BASELINE),
        rules=settled(catalogue_rules(catalogue_specs(root))),
    )


def catalogue_specs(root: Path) -> FrozenOrderedDict[str, str]:
    domains = repository_data.domains(root / DOMAINS)
    specs = (root / BEHAVIOURS / f"{domain}.md" for domain in domains)
    return FrozenOrderedDict(
        (str(spec), spec.read_text(encoding="utf-8")) for spec in specs
    )


def resolved_source(root: Path, *, source: str) -> Path:
    return settled(
        owned_source(
            (root / settled(source_path(source))).resolve(),
            adapters=FrozenList(
                (root / adapter.parent).resolve() / adapter.name
                for adapter in ADAPTERS
            ),
            folders=FrozenList(
                (root / folder).resolve() for folder in OWNER_FOLDERS
            ),
        )
    )


def sources(root: Path, *, loaded: Manifest) -> FrozenOrderedDict[str, bytes]:
    for file in loaded.callers:
        _ = resolved_source(root, source=file)
    return FrozenOrderedDict(
        (entry.file, resolved_source(root, source=entry.file).read_bytes())
        for entry in loaded.faults
    )


def selectable_files(
    root: Path, *, inputs: FrozenInputs, loaded: Manifest
) -> FrozenOrderedDict[PurePosixPath, bytes]:
    files = FrozenOrderedDict(
        (PurePosixPath(path.relative_to(root)), data)
        for path, data in inputs.files.items()
        if data is not None
    )
    syntax = FrozenOrderedDict(
        (
            file,
            rust.parse(
                settled(source_bytes(files, path=settled(source_path(file))))
            ),
        )
        for file in instrumented_files(loaded)
    )
    return settled(selectable_sources(files, syntax=syntax, loaded=loaded))


def remove_stale(tree: Path, *, files: Mapping[PurePosixPath, bytes]) -> None:
    for directory, _, names in walk(tree, topdown=False):
        folder = Path(directory)
        for name in names:
            if PurePosixPath((folder / name).relative_to(tree)) not in files:
                (folder / name).unlink()
        if folder != tree and not any(folder.iterdir()):
            folder.rmdir()


def sync_tree(
    root: Path, *, tree: Path, files: Mapping[PurePosixPath, bytes]
) -> None:
    remove_stale(tree, files=files)
    for relative, data in files.items():
        copied = tree / relative
        if (
            copied.is_symlink()
            or not copied.is_file()
            or copied.read_bytes() != data
        ):
            copied.unlink(missing_ok=True)
            copied.parent.mkdir(parents=True, exist_ok=True)
            _ = copied.write_bytes(data)
        copied.chmod((root / relative).stat().st_mode & 0o7777)


def check_dependencies(root: Path, *, tree: Path) -> None:
    settled(
        check_selector_dependencies(
            replay_dependencies(root, locked=True),
            selectable=replay_dependencies(tree, locked=False),
        )
    )


@final
@record
class Build:
    tree: Path
    executable: Path
    environment: Mapping[str, str]


@final
@record
class SelectableTree:
    build: Build
    frozen: FrozenInputs


def in_order[V](
    jobs: Sequence[Callable[[], Logged[V]]], *, workers: int
) -> Generator[V]:
    with ThreadPoolExecutor(workers) as pool:
        futures = FrozenList(pool.submit(job) for job in jobs)
        try:
            for future in futures:
                done = future.result()
                for line in done.lines:
                    shown(line)
                yield done.value
        finally:
            pool.shutdown(cancel_futures=True)


def check_baseline(build: Build, *, case: str) -> Logged[Receipt | None]:
    replay = run_case(
        build.tree,
        case=case,
        executable=build.executable,
        environment=build.environment,
    )
    return baseline_verdict(case, replay=replay)


def check_fault(
    build: Build, *, ordinal: int, entry: Fault, baseline: Receipt
) -> Logged[str | None]:
    selected = FrozenOrderedDict({
        **build.environment,
        "GAMMA_ACTIVE": str(ordinal),
    })
    faulty = run_case(
        build.tree,
        case=entry.case,
        executable=build.executable,
        environment=selected,
    )
    restored = run_case(
        build.tree,
        case=entry.case,
        executable=build.executable,
        environment=build.environment,
    )
    return fault_verdict(
        entry,
        faulty=faulty,
        restored=restored,
        baseline=baseline,
        crashes=CRASHES,
    )


def check_phase(tree: Path, *, frozen: FrozenInputs, phase: str) -> None:
    try:
        shown(frozen.check(tree))
    except ValueError as error:
        message = f"{phase}: {error}"
        raise ValueError(message) from error


def until_missing(
    results: Iterator[Receipt | None], *, cases: Iterable[str]
) -> Iterator[tuple[str, Receipt]]:
    for case in cases:
        match next(results, None):
            case Receipt() as result:
                yield case, result
            case _:
                return


def replay_selectable(
    build: Build, *, faults: Sequence[Fault], frozen: FrozenInputs, workers: int
) -> FrozenList[str]:
    cases = FrozenList(FrozenOrderedSet(entry.case for entry in faults))
    baseline_jobs = FrozenList(
        partial(check_baseline, build, case=case) for case in cases
    )
    with closing(in_order(baseline_jobs, workers=workers)) as results:
        baselines = FrozenOrderedDict(until_missing(results, cases=cases))
    check_phase(build.tree, frozen=frozen, phase="baseline phase")
    if unchecked := FrozenList(case for case in cases if case not in baselines):
        first, *_ = unchecked
        return FrozenList((f"BASELINE FAILED {first}",))
    fault_jobs = FrozenList(
        partial(
            check_fault, build, ordinal=ordinal, entry=entry, baseline=baseline
        )
        for ordinal, entry in enumerate(faults, 1)
        if (baseline := baselines.get(entry.case)) is not None
    )
    verdicts = FrozenList(in_order(fault_jobs, workers=workers))
    check_phase(build.tree, frozen=frozen, phase="fault phase")
    return FrozenList(failure for failure in verdicts if failure is not None)


def replay_environment(
    root: Path,
    *,
    environment: Mapping[str, str] | None = None,
) -> FrozenOrderedDict[str, str]:
    active = FrozenOrderedDict(
        (name, value)
        for name, value in inherited(environment).items()
        if name not in SELECTOR_VARIABLES
    )
    resolved = FrozenOrderedDict(
        (name, str((root / value).resolve()))
        for name in REPLAY_SOURCES
        if (value := active.get(name))
    )
    return active | resolved


def selectable_build[V](
    root: Path,
    *,
    inputs: FrozenInputs,
    loaded: Manifest,
    use: Callable[[SelectableTree], V],
    environment: Mapping[str, str] | None = None,
) -> V:
    settings = replay_environment(root, environment=environment)
    scratch = root / SELECTABLE
    scratch.mkdir(parents=True, exist_ok=True)
    with (scratch / "lock").open("w") as lock:
        flock(lock, LOCK_EX)
        tree = scratch / "source"
        sync_tree(
            root,
            tree=tree,
            files=selectable_files(root, inputs=inputs, loaded=loaded),
        )
        shown(inputs.check(root))
        check_dependencies(root, tree=tree)
        frozen = capture(tree, listing=scratch_files)
        executable = build_executable(
            tree,
            target=scratch / "build",
            faults=loaded.faults,
            environment=environment,
        )
        shown(frozen.check(tree))
        used = use(
            SelectableTree(
                build=Build(
                    tree=tree, executable=executable, environment=settings
                ),
                frozen=frozen,
            )
        )
        shown(inputs.check(root))
    return used


class SelectableBuilder[V](Protocol):
    def __call__(
        self,
        root: Path,
        *,
        inputs: FrozenInputs,
        loaded: Manifest,
        use: Callable[[SelectableTree], V],
    ) -> V: ...


def run_selectable(
    root: Path,
    *,
    inputs: FrozenInputs,
    loaded: Manifest,
    builder: SelectableBuilder[FrozenList[str]] | None = None,
    environment: Mapping[str, str] | None = None,
) -> int:
    started = perf_counter()

    def replay(selectable: SelectableTree) -> FrozenList[str]:
        return replay_selectable(
            selectable.build,
            faults=loaded.faults,
            frozen=selectable.frozen,
            workers=len(sched_getaffinity(0)),
        )

    build = (
        builder
        if builder is not None
        else partial(selectable_build, environment=environment)
    )
    failures = build(root, inputs=inputs, loaded=loaded, use=replay)
    elapsed = perf_counter() - started
    shown(timing(f"selectable faults={len(loaded.faults)}", seconds=elapsed))
    if failures:
        shown(failed_line(failures))
    return 1 if failures else 0


def built(_selectable: SelectableTree) -> int:
    return 0


def build_selectable(
    root: Path,
    *,
    inputs: FrozenInputs,
    loaded: Manifest,
    builder: SelectableBuilder[int] = selectable_build,
) -> int:
    started = perf_counter()
    status = builder(root, inputs=inputs, loaded=loaded, use=built)
    elapsed = perf_counter() - started
    shown(timing("selectable build", seconds=elapsed))
    return status


def parser() -> ArgumentParser:
    made = ArgumentParser(
        description="Check the replay fault manifest and report its rule coverage.",
        allow_abbrev=False,
    )
    commands = made.add_subparsers(dest="command", required=True)
    _ = commands.add_parser(
        "validate", help="validate the manifest without running replay"
    )
    rules = commands.add_parser(
        "rule-coverage",
        help="report every catalogue rule using logs from reviewed runs of this roster",
    )
    _ = rules.add_argument("logs", nargs="*", type=Path, metavar="LOG")
    return made


def faults_parser() -> ArgumentParser:
    made = ArgumentParser(
        prog="run faults",
        description="Check replay fault detection and restoration in one selectable build.",
        allow_abbrev=False,
    )
    modes = made.add_subparsers(dest="command")
    _ = modes.add_parser(
        "build",
        help="build the selectable replay binary without running replay",
    )
    return made


def validated(root: Path, *, raw: bytes) -> tuple[Manifest, Coverage]:
    loaded = fault_manifest(raw.decode())
    known = coverage_inputs(root)
    settled(validate_coverage(known, faults=loaded.faults))
    anchored = sources(root, loaded=loaded)
    _ = settled(validate_anchors(loaded.faults, sources=anchored))
    return loaded, known


def run(arguments: Sequence[str], *, root: Path) -> int:
    parsed = parser().parse_args(arguments, namespace=Arguments())
    raw = (root / MANIFEST).read_bytes()
    loaded, known = validated(root, raw=raw)
    if parsed.command == "rule-coverage":
        logs = FrozenList(
            log.read_text(encoding="utf-8") for log in parsed.logs
        )
        coverage_lines = rule_coverage(
            known.rules, faults=loaded.faults, logs=logs
        )
        _ = sys.stdout.write("\n".join(coverage_lines) + "\n")
    return 0


def prepared(root: Path) -> tuple[FrozenInputs, Manifest]:
    raw = (root / MANIFEST).read_bytes()
    loaded, _ = validated(root, raw=raw)
    inputs = capture(root)
    if inputs.files.get(root / MANIFEST) != raw:
        message = "fault manifest changed during validation"
        raise ValueError(message)
    return inputs, loaded


class SelectableRun(Protocol):
    def __call__(
        self, root: Path, *, inputs: FrozenInputs, loaded: Manifest
    ) -> int: ...


def replay_faults(
    root: Path,
    *,
    environment: Mapping[str, str] | None = None,
    select: SelectableRun | None = None,
) -> int:
    settings = inherited(environment)
    if status := check_cache(settings.get("SM_CACHE"), root):
        return status
    inputs, loaded = prepared(root)
    selected = (
        select
        if select is not None
        else partial(run_selectable, environment=settings)
    )
    return selected(root, inputs=inputs, loaded=loaded)


def faults(arguments: Sequence[str], *, root: Path = ROOT) -> int:
    parsed = faults_parser().parse_args(arguments, namespace=Arguments())
    if parsed.command == "build":
        inputs, loaded = prepared(root)
        return build_selectable(root, inputs=inputs, loaded=loaded)
    return supplied(
        lambda environment: replay_faults(root, environment=environment)
    )


def main() -> int:
    return run(sys.argv[1:], root=ROOT)
