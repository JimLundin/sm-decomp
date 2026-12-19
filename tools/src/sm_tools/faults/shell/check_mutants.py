import re
import sys
from argparse import ArgumentParser
from collections.abc import (
    Callable,
    Generator,
    Iterable,
    Iterator,
)
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from contextvars import ContextVar
from fcntl import LOCK_EX, flock
from functools import partial
from json import dumps
from os import environ, fsdecode, sched_getaffinity, walk
from pathlib import Path, PurePosixPath
from signal import SIGABRT, SIGBUS, SIGFPE, SIGILL, SIGSEGV
from time import perf_counter
from typing import Annotated, Final, NotRequired, Protocol, TypedDict, final

from pydantic import Field
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
    ReadableMapping,
    ReadableSequence,
)
from std.decode import decoded_toml
from std.record import record, stateful
from std.result import Ok, Result, catching
from std.schema import TomlValue

from sm_tools.ci.core.replay_selection import BASELINE, INDEX, played_window
from sm_tools.ci.shell.replay_data import check_cache, supplied
from sm_tools.core.engine_runner import (
    BuildError,
    CargoTarget,
    failed_line,
    timing,
)
from sm_tools.faults.core.check_mutants import (
    ADAPTERS,
    BEHAVIOURS,
    DOMAINS,
    MANIFEST,
    OWNER_FOLDERS,
    RUST_PANIC,
    SELECTABLE,
    Coverage,
    Fault,
    Logged,
    Manifest,
    Receipt,
    Replay,
    SourceKey,
    baseline_verdict,
    catalogue_rules,
    check_inputs,
    coverage,
    fault_verdict,
    manifest,
    owned_source,
    replay_command,
    rule_coverage,
    scenarios,
    source_path,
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
from sm_tools.repository.core.data import ReplayCaseId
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
from sm_tools.shell.io import (
    ensure_directory,
    file_task,
    is_file,
    read_bytes,
    resolved,
)
from sm_tools.shell.process import output
lazy from sm_tools.ci.core.replay_selection import PlayedWindow
lazy from sm_tools.repository.core.cargo_graph import Resolved

REPLAY_PACKAGES: Final = FrozenOrderedSet[str](("verify",))
REPLAY_EDGES: Final = FrozenOrderedSet[str](("normal", "build"))
REPLAY_CRASH_SIGNALS: Final = (SIGSEGV, SIGABRT, SIGILL, SIGBUS, SIGFPE)
CRASHES: Final = FrozenList((
    RUST_PANIC,
    *(-number for number in REPLAY_CRASH_SIGNALS),
))
SELECTOR_VARIABLES: Final = ("GAMMA_ACTIVE", "GAMMA_REACH")
REPLAY_SOURCES: Final = ("SM_ROM", "SM_CACHE", "SM_AUDIO_NATIVE", "SM_BUNDLE")
RECEIPT_PREFIXES: Final = ("format = 1", "replay: format = 1")
PASSED: Final = FrozenOrderedDict.of({"status": "pass"})

FOCUSED: Final = ContextVar("focused", default=False)
DETAILS: Final = ("TIMING ", "SELECTOR OFF ", "RECEIPTS ")

type Listing = Callable[[Path], Iterator[Path]]


type Named = Annotated[str, Field(min_length=1)]


@final
@record
class FaultDocument:
    fault: Annotated[FrozenList[Fault], Field(min_length=1)]
    runtime_callers: FrozenOrderedDict[
        SourceKey, Annotated[FrozenList[Named], Field(min_length=1)]
    ] = FrozenOrderedDict[SourceKey, FrozenList[str]]()


class ReplayOutcome(TypedDict, extra_items=TomlValue):
    status: str
    cut: NotRequired[int]
    field: NotRequired[str]


class ReplayCaseRow(TypedDict, extra_items=TomlValue):
    id: ReplayCaseId
    outcome: ReplayOutcome


class ReplayReceipt(TypedDict, extra_items=TomlValue):
    format: int
    cases: Annotated[
        FrozenList[ReplayCaseRow], Field(min_length=1, max_length=1)
    ]


PLAYED_STATUS: Final = re.compile(r"(?: stop=At\(|^replay: played: )(\w+) ")
PLAYED_DIFFERENCE: Final = re.compile(
    r' stop=At\(Difference \{ cut: ([0-9]+), field: "([^"\n]+)"'
)
WORD_START: Final = re.compile(r"(?<!^)(?=[A-Z])")


def settled[T](found: Result[T, ValueError], *, origin: str = "") -> T:
    match found:
        case Ok(value):
            return value
        case _:
            error = found.error
            if origin:
                message = f"{origin}: {error}"
                raise ValueError(message) from error
            raise error


def shown(line: str) -> None:
    if FOCUSED.get() and line.startswith(DETAILS):
        return
    _ = sys.stdout.write(f"{line}\n")
    _ = sys.stdout.flush()


def fault_manifest(source: str) -> Manifest:
    return settled(decoded_manifest(source), origin=MANIFEST)


@catching(ValueError)
def decoded_manifest(source: str) -> Manifest:
    data = decoded(decoded_toml(source, FaultDocument), MANIFEST)
    return settled(manifest(data.fault, callers=data.runtime_callers))


def receipt_of(
    observed: ReadableMapping[str, object], *, status: str, location: str = ""
) -> Receipt:
    return Receipt(
        canonical=dumps(
            observed, sort_keys=True, separators=(",", ":"), default=dict
        ),
        status=status,
        passed=observed.get("outcome") == PASSED,
        location=location,
    )


def played_status(line: str) -> str:
    if " stop=End " in line:
        return "pass"
    if found := PLAYED_STATUS.search(line):
        return WORD_START.sub("-", found[1]).lower()
    return "other"


def played_receipt(
    output: str, *, case: str, window: PlayedWindow
) -> Receipt | None:
    lines = FrozenList(
        line
        for line in output.splitlines()
        if line.startswith((
            f"PLAYED_ALONE row={window.row} start={window.start} ",
            "replay: played: ",
        ))
    )
    if len(lines) != 1:
        return None
    [line] = lines
    status = played_status(line)
    if (
        status == "pass"
        and f" held={window.end - window.start} stop=End " not in line
    ):
        return None
    difference = PLAYED_DIFFERENCE.search(line)
    return receipt_of(
        FrozenOrderedDict.of({
            "id": case,
            "report": line,
            "outcome": FrozenOrderedDict.of({"status": status}),
        }),
        status=status,
        location=(
            f" at cut {difference.group(1)} on {difference.group(2)}"
            if difference
            else ""
        ),
    )


def receipt_at(output: str, *, prefix: str, case: str) -> Receipt | None:
    start = output.find(prefix)
    if start < 0:
        return None
    text = output[start:].removeprefix("replay: ")
    match decoded_toml(text, ReplayReceipt):
        case Ok(
            {
                "format": 1,
                "cases": [
                    {"id": identity, "outcome": {"status": status}} as observed
                ],
            }
        ) if identity == case:
            outcome = observed.get("outcome")
            cut = outcome.get("cut")
            field = outcome.get("field")
            location = (
                f" at cut {cut} on {field}"
                if cut is not None and field is not None
                else ""
            )
            return receipt_of(observed, status=status, location=location)
        case _:
            return None


def receipt(output: str, *, case: str) -> Receipt | None:
    if window := played_window(case):
        return played_receipt(output, case=case, window=window)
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
    logs: ReadableSequence[Path] = ()
    case: str | None = None
    name: str | None = None
    query: str = ""


def tracked_inputs(root: Path) -> Iterator[Path]:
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
    return (
        root / fsdecode(name) for name in listed.stdout.split(b"\0") if name
    )


def scratch_files(tree: Path) -> Iterator[Path]:
    for directory, _, names in walk(tree):
        for name in names:
            yield Path(directory, name)


def read_inputs(paths: Iterable[Path]) -> OrderedMapping[Path, bytes | None]:
    return FrozenOrderedDict(
        (path, path.read_bytes() if path.exists() else None) for path in paths
    )


@final
@stateful
class FrozenInputs:
    files: OrderedMapping[Path, bytes | None]
    listing: Listing = tracked_inputs

    def check(self, root: Path) -> str:
        started = perf_counter()
        current = file_task(read_inputs, self.files)
        settled(
            check_inputs(
                self.files,
                listed=file_task(FrozenOrderedSet[Path], self.listing(root)),
                current=current,
            )
        )
        return timing("input-check", seconds=perf_counter() - started)


def capture(root: Path, *, listing: Listing = tracked_inputs) -> FrozenInputs:
    return FrozenInputs(
        files=file_task(read_inputs, listing(root)), listing=listing
    )


def inherited(
    environment: ReadableMapping[str, str] | None,
) -> ReadableMapping[str, str]:
    if environment is None:
        return environ
    return environment


def build_executable(
    root: Path,
    *,
    target: Path,
    faults: ReadableSequence[Fault] = (),
    environment: ReadableMapping[str, str] | None = None,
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
            (error.file, read_bytes(root / error.file))
            for error in errors
            if error.file and is_file(root / error.file)
        )
        _ = sys.stderr.writelines(
            f"{named_error(error, sources=sources, faults=faults)}\n"
            for error in errors
        )
        raise CargoBuildError(command, built, errors=errors)
    packages = workspace_packages(root, cargo)
    match packages.get(resolved(root) / "crates/verify"):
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
        status=status,
        receipt=receipt(output, case=case),
        seconds=seconds,
        diagnostics=FrozenList(
            line
            for line in output.splitlines()
            if line.startswith((
                "replay baseline:",
                "Reproduce with ",
                "replay: baseline:",
            ))
        )
        if status
        else FrozenList(),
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


def catalogue_specs(root: Path) -> Iterator[tuple[PurePosixPath, str]]:
    domains = repository_data.domains(root / DOMAINS)
    specs = FrozenOrderedSet(
        root / BEHAVIOURS / f"{domain}.md" for domain in domains
    )
    return (
        (PurePosixPath(spec), spec.read_text(encoding="utf-8"))
        for spec in specs
    )


def resolved_source(root: Path, *, source: SourceKey) -> Path:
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


def sources(
    root: Path, *, loaded: Manifest
) -> OrderedMapping[SourceKey, bytes]:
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


def remove_stale(
    tree: Path, *, files: ReadableMapping[PurePosixPath, bytes]
) -> None:
    for directory, _, names in walk(tree, topdown=False):
        folder = Path(directory)
        for name in names:
            path = folder / name
            if PurePosixPath(path.relative_to(tree)) not in files:
                path.unlink()
        if folder != tree and not any(folder.iterdir()):
            folder.rmdir()


def sync_tree(
    root: Path, *, tree: Path, files: ReadableMapping[PurePosixPath, bytes]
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
    environment: FrozenOrderedDict[str, str]

    def run(self, case: str, *, ordinal: int | None = None) -> Replay:
        command = replay_command(
            case,
            executable=str(self.executable),
            environment=self.environment,
            injected=ordinal is not None,
        )
        environment = (
            self.environment
            | FrozenOrderedDict.of({"GAMMA_ACTIVE": str(ordinal)})
            if ordinal is not None
            else self.environment
        )
        started = perf_counter()
        done = output(*command, cwd=str(self.tree), env=environment)
        observed = done.stderr if done.returncode else done.stdout
        return replay_result(
            done.returncode,
            output=observed.decode("utf-8", errors="replace"),
            case=case,
            seconds=perf_counter() - started,
        )


@final
@stateful
class SelectableTree:
    build: Build
    frozen: FrozenInputs


def in_order[V](
    jobs: ReadableSequence[Callable[[], Logged[V]]], *, workers: int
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
    return baseline_verdict(case, replay=build.run(case))


def check_fault(
    build: Build, *, ordinal: int, entry: Fault, baseline: Receipt
) -> Logged[str | None]:
    return fault_verdict(
        entry,
        faulty=build.run(entry.case, ordinal=ordinal),
        restored=build.run(entry.case),
        baseline=baseline,
        crashes=CRASHES,
    )


def check_phase(tree: Path, *, frozen: FrozenInputs, phase: str) -> None:
    settled(shown_input_check(tree, frozen=frozen), origin=phase)


@catching(ValueError)
def shown_input_check(tree: Path, *, frozen: FrozenInputs) -> None:
    shown(frozen.check(tree))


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
    build: Build,
    *,
    faults: OrderedMapping[int, Fault],
    frozen: FrozenInputs,
    workers: int,
) -> OrderedSequence[str]:
    cases = FrozenOrderedSet(entry.case for entry in faults.values())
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
        for ordinal, entry in faults.items()
        if (baseline := baselines.get(entry.case)) is not None
    )
    verdicts = FrozenList(in_order(fault_jobs, workers=workers))
    check_phase(build.tree, frozen=frozen, phase="fault phase")
    return FrozenList(failure for failure in verdicts if failure is not None)


def replay_environment(
    root: Path,
    *,
    environment: ReadableMapping[str, str] | None = None,
) -> Iterator[tuple[str, str]]:
    return (
        (
            name,
            str((root / value).resolve())
            if value and name in REPLAY_SOURCES
            else value,
        )
        for name, value in inherited(environment).items()
        if name not in SELECTOR_VARIABLES
    )


def selectable_build[V](
    root: Path,
    *,
    inputs: FrozenInputs,
    loaded: Manifest,
    use: Callable[[SelectableTree], V],
    environment: ReadableMapping[str, str] | None = None,
) -> V:
    settings = FrozenOrderedDict(
        replay_environment(root, environment=environment)
    )
    scratch = root / SELECTABLE
    ensure_directory(scratch)
    with (scratch / "lock").open("w") as lock:
        flock(lock, LOCK_EX)
        tree = scratch / "source"
        file_task(
            sync_tree,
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
    builder: SelectableBuilder[OrderedSequence[str]] = selectable_build,
    selection: Arguments | None = None,
) -> int:
    started = perf_counter()

    options = selection or Arguments()
    selected = loaded.select(case=options.case, name=options.name)
    if not selected:
        subject = (
            f"case {options.case!r}"
            if options.case is not None
            else f"fault {options.name!r}"
        )
        _ = sys.stderr.write(
            f"No assigned faults for {subject}. Use run list to find cases and faults.\n"
        )
        return 2

    def replay(selectable: SelectableTree) -> OrderedSequence[str]:
        return replay_selectable(
            selectable.build,
            faults=selected,
            frozen=selectable.frozen,
            workers=len(sched_getaffinity(0)),
        )

    focused = options.case is not None or options.name is not None
    with FOCUSED.set(focused):
        failures = builder(root, inputs=inputs, loaded=loaded, use=replay)
    return show_results(
        failures,
        count=len(selected),
        elapsed=perf_counter() - started,
        focused=focused,
    )


def show_results(
    failures: ReadableSequence[str],
    *,
    count: int,
    elapsed: float,
    focused: bool,
) -> int:
    if not focused:
        shown(timing(f"selectable faults={count}", seconds=elapsed))
    if failures:
        shown(failed_line(failures))
        return 1
    if focused:
        noun = "fault" if count == 1 else "faults"
        shown(f"{count} {noun} detected and restored in {elapsed:.2f}s")
    return 0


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
    modes = made.add_mutually_exclusive_group()
    _ = modes.add_argument(
        "--case",
        metavar="ID",
        help="check the faults for an indexed ID or a ROW/START-END window",
    )
    _ = modes.add_argument("--name", help="check one named fault")
    _ = modes.add_argument(
        "command",
        nargs="?",
        choices=("build",),
        help="build the selectable replay binary without running replay",
    )
    return made


def validated(root: Path, *, raw: bytes) -> tuple[Manifest, Coverage]:
    loaded = fault_manifest(raw.decode())
    known = coverage_inputs(root)
    settled(validate_coverage(known, faults=loaded.faults))
    anchored = file_task(sources, root, loaded=loaded)
    _ = settled(validate_anchors(loaded.faults, sources=anchored))
    return loaded, known


def run(arguments: ReadableSequence[str], *, root: Path) -> int:
    parsed = parser().parse_args(arguments, namespace=Arguments())
    raw = read_bytes(root / MANIFEST)
    loaded, known = validated(root, raw=raw)
    if parsed.command == "rule-coverage":
        logs = FrozenList(
            file_task(log.read_text, encoding="utf-8") for log in parsed.logs
        )
        coverage_lines = rule_coverage(
            known.rules, faults=loaded.faults, logs=logs
        )
        _ = sys.stdout.write("\n".join(coverage_lines) + "\n")
    return 0


def prepared(root: Path) -> tuple[FrozenInputs, Manifest]:
    raw = read_bytes(root / MANIFEST)
    loaded, _ = validated(root, raw=raw)
    inputs = capture(root)
    if inputs.files.get(root / MANIFEST) != raw:
        message = "fault manifest changed during validation"
        raise ValueError(message)
    return inputs, loaded


def replay_faults(
    root: Path,
    *,
    environment: ReadableMapping[str, str],
    selection: Arguments | None = None,
) -> int:
    if status := check_cache(environment.get("SM_CACHE"), root):
        return status
    inputs, loaded = prepared(root)
    return run_selectable(
        root,
        inputs=inputs,
        loaded=loaded,
        selection=selection,
        builder=partial(selectable_build, environment=environment),
    )


def list_cases(arguments: ReadableSequence[str], *, root: Path = ROOT) -> int:
    parser = ArgumentParser(
        prog="run list",
        description="List replay cases and their assigned faults.",
    )
    _ = parser.add_argument(
        "query",
        nargs="?",
        default="",
        help="part of a case ID, rule or fault name",
    )
    options = parser.parse_args(arguments, namespace=Arguments())
    loaded = fault_manifest(read_bytes(root / MANIFEST).decode())
    matches = FrozenList(
        scenarios(
            repository_data.index(root / INDEX),
            faults=loaded.faults,
            query=options.query,
        )
    )
    if not matches:
        parser.error(f"no matches for {options.query!r}")
    shown("\n".join(matches))
    return 0


def faults(arguments: ReadableSequence[str], *, root: Path = ROOT) -> int:
    parsed = faults_parser().parse_args(arguments, namespace=Arguments())
    if parsed.command == "build":
        inputs, loaded = prepared(root)
        return build_selectable(root, inputs=inputs, loaded=loaded)

    def replay(environment: ReadableMapping[str, str]) -> int:
        return replay_faults(root, environment=environment, selection=parsed)

    return supplied(replay)


def main() -> int:
    return run(sys.argv[1:], root=ROOT)
