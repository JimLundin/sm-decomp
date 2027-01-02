import re
import sys
from collections.abc import (
    Callable,
    Generator,
    Iterable,
    Iterator,
)
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from contextvars import ContextVar
from functools import partial
from json import dumps
from os import environ, fsdecode, sched_getaffinity, walk
from pathlib import Path, PurePosixPath
from signal import SIGABRT, SIGBUS, SIGFPE, SIGILL, SIGSEGV
from typing import (
    Annotated,
    Final,
    Literal,
    NotRequired,
    Protocol,
    TypedDict,
    final,
)

import standards_cli.arguments
from standards_cli.schema import Help, Positional
from std.codec import Toml, TomlValue
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
)
from std.record import record, stateful
from std.result import Ok, Result, catching
from std.schema import Length

from sm_tools.core.ci.replay_selection import BASELINE, INDEX, played_window
from sm_tools.core.engine_runner import (
    BuildError,
    CargoTarget,
    failed_line,
    timing,
)
from sm_tools.core.faults.check_mutants import (
    ADAPTERS,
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
from sm_tools.core.faults.selectable_faults import (
    check_selector_dependencies,
    instrumented_files,
    named_error,
    selectable_sources,
    source_bytes,
)
from sm_tools.core.repository import rust
from sm_tools.core.repository.data import ReplayCaseId
from sm_tools.shell.application import repository_data
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.engine_runner import (
    CargoBuildError,
    messages,
    reported_executable,
    workspace_packages,
)
from sm_tools.shell.application.io import (
    directory_entries,
    ensure_directory,
    file_task,
    is_file,
    locked_file,
    read_bytes,
    resolved,
    text_output,
)
from sm_tools.shell.application.process import output
from sm_tools.shell.application.repository.behaviours import spec_paths
from sm_tools.shell.application.timing import timer
from sm_tools.shell.interfaces.ci.replay_data import check_cache, supplied
lazy from sm_tools.core.ci.replay_selection import PlayedWindow

REPLAY_CRASH_SIGNALS: Final = (SIGSEGV, SIGABRT, SIGILL, SIGBUS, SIGFPE)
CRASHES: Final = FrozenList(
    RUST_PANIC,
    *(-number for number in REPLAY_CRASH_SIGNALS),
)
SELECTOR_VARIABLES: Final = ("GAMMA_ACTIVE", "GAMMA_REACH")
REPLAY_SOURCES: Final = ("SM_ROM", "SM_CACHE", "SM_AUDIO_NATIVE", "SM_BUNDLE")
RECEIPT_PREFIXES: Final = ("format = 1", "replay: format = 1")
PASSED: Final = FrozenOrderedDict.of({"status": "pass"})

FOCUSED: Final = ContextVar("focused", default=False)
DETAILS: Final = ("TIMING ", "SELECTOR OFF ", "RECEIPTS ")

type Listing = Callable[[Path], Iterator[Path]]


type Named = Annotated[str, Length(least=1)]


@final
@record
class FaultDocument:
    fault: Annotated[FrozenList[Fault], Length(least=1)]
    runtime_callers: FrozenOrderedDict[
        SourceKey, Annotated[FrozenList[Named], Length(least=1)]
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
    cases: Annotated[FrozenList[ReplayCaseRow], Length(least=1, most=1)]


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
    data = decoded(Toml(FaultDocument).parse(source), MANIFEST)
    return settled(manifest(data.fault, callers=data.runtime_callers))


def receipt_of(
    observed: OrderedMapping[str, object],
    *,
    status: str,
    location: str = "",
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
    output: str,
    *,
    case: str,
    window: PlayedWindow,
) -> Receipt | None:
    lines = FrozenList.of(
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
    match Toml(ReplayReceipt).parse(text):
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
            return receipt_of(
                FrozenOrderedDict.of(observed), status=status, location=location
            )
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
@record
class Arguments:
    action: Annotated[
        Literal["build"] | None,
        Positional(
            text="build the selectable replay binary without running replay"
        ),
    ] = None
    case: Annotated[
        str | None,
        Help(
            exclusive="selector",
            metavar="ID",
            text="check the faults for an indexed ID or a ROW/START-END window",
        ),
    ] = None
    name: Annotated[
        str | None, Help(exclusive="selector", text="check one named fault")
    ] = None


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
    for directory, _, names in file_task(walk, tree):
        for name in names:
            yield Path(directory) / name


def read_inputs(paths: Iterable[Path]) -> OrderedMapping[Path, bytes | None]:
    return FrozenOrderedDict.of_pairs(
        (path, path.read_bytes() if path.exists() else None) for path in paths
    )


@final
@stateful
class FrozenInputs:
    files: OrderedMapping[Path, bytes | None]
    listing: Listing = tracked_inputs

    def check(self, root: Path) -> str:
        duration = timer()
        current = file_task(read_inputs, self.files)
        listed = file_task(FrozenOrderedSet[Path].of, self.listing(root))
        settled(
            check_inputs(
                self.files,
                listed=listed,
                current=current,
            )
        )
        return timing("input-check", seconds=duration())


def capture(root: Path, *, listing: Listing = tracked_inputs) -> FrozenInputs:
    return FrozenInputs(
        files=file_task(read_inputs, listing(root)), listing=listing
    )


def inherited(
    environment: OrderedMapping[str, str] | None,
) -> OrderedMapping[str, str]:
    if environment is None:
        return FrozenOrderedDict.of(environ)
    return environment


NO_FAULTS: Final = FrozenList[Fault]()


def build_executable(
    root: Path,
    *,
    target: Path,
    faults: OrderedSequence[Fault] = NO_FAULTS,
    environment: OrderedMapping[str, str] | None = None,
) -> Path:
    cargo = inherited(environment).get("CARGO", "cargo")
    duration = timer()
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
    built = output(*command, cwd=root, env=environment)
    elapsed = duration()
    shown(timing("compilation", seconds=elapsed))
    report = messages(built.stdout.decode("utf-8", errors="replace"))
    if built.returncode:
        errors = FrozenList.of(
            row for row in report if isinstance(row, BuildError)
        )
        sources = FrozenOrderedDict.of_pairs(
            (error.file, read_bytes(root / error.file))
            for error in errors
            if error.file and is_file(root / error.file)
        )
        _ = sys.stderr.writelines(
            f"{named_error(error, sources=sources, faults=faults)}\n"
            for error in errors
        )
        raise CargoBuildError(FrozenList.of(command), built, errors=errors)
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
    status: int,
    *,
    output: str,
    case: str,
    seconds: float,
) -> Replay:
    return Replay(
        status=status,
        receipt=receipt(output, case=case),
        seconds=seconds,
        diagnostics=FrozenList.of(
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


def replay_dependencies(tree: Path, *, locked: bool) -> Iterator[str]:
    selected = output(
        "cargo",
        "tree",
        *(("--locked",) if locked else ()),
        "--package=verify",
        "--edges=normal,build",
        "--prefix=none",
        "--format={p} [{f}]",
        "--color=never",
        cwd=tree,
        check=True,
    )
    root = f" ({resolved(tree)}/"
    for line in selected.stdout.decode().splitlines():
        yield line.removesuffix(" (*)").replace(root, " (")


def coverage_inputs(root: Path) -> Coverage:
    rules = catalogue_rules(catalogue_specs(root))
    return coverage(
        repository_data.index(root / INDEX),
        baseline=repository_data.baseline(root / BASELINE),
        rules=settled(rules),
    )


def catalogue_specs(root: Path) -> Iterator[tuple[PurePosixPath, str]]:
    pages = spec_paths(root)
    for domain in repository_data.domains(root / DOMAINS):
        match pages.get(domain):
            case None:
                message = f"{DOMAINS}: no behaviour spec for {domain}"
                raise ValueError(message)
            case spec:
                yield PurePosixPath(spec), spec.read_text(encoding="utf-8")


def resolved_source(root: Path, *, source: SourceKey) -> Path:
    relative = settled(source_path(source))
    found = owned_source(
        resolved(root / relative),
        adapters=FrozenOrderedSet.of(
            resolved(root / adapter.parent) / adapter.name
            for adapter in ADAPTERS
        ),
        folders=FrozenList.of(
            resolved(root / folder) for folder in OWNER_FOLDERS
        ),
    )
    return settled(found)


def sources(
    root: Path,
    *,
    loaded: Manifest,
) -> OrderedMapping[SourceKey, bytes]:
    for file in loaded.callers:
        _ = resolved_source(root, source=file)
    return FrozenOrderedDict.of_pairs(
        (entry.file, resolved_source(root, source=entry.file).read_bytes())
        for entry in loaded.faults
    )


def selectable_files(
    root: Path,
    *,
    inputs: FrozenInputs,
    loaded: Manifest,
) -> FrozenOrderedDict[PurePosixPath, bytes]:
    files = FrozenOrderedDict.of_pairs(
        (PurePosixPath(path.relative_to(root)), data)
        for path, data in inputs.files.items()
        if data is not None
    )
    paths = (
        (file, settled(source_path(file)))
        for file in instrumented_files(loaded)
    )
    contents = (
        (file, settled(source_bytes(files, path=path))) for file, path in paths
    )
    syntax = FrozenOrderedDict.of_pairs(
        (file, rust.parse(content)) for file, content in contents
    )
    return settled(selectable_sources(files, syntax=syntax, loaded=loaded))


def remove_stale(
    tree: Path,
    *,
    files: OrderedMapping[PurePosixPath, bytes],
) -> None:
    for directory, _, names in file_task(walk, tree, topdown=False):
        folder = Path(directory)
        for name in names:
            path = folder / name
            if PurePosixPath(path.relative_to(tree)) not in files:
                file_task(path.unlink)
        if folder != tree and not directory_entries(folder):
            file_task(folder.rmdir)


def sync_tree(
    root: Path,
    *,
    tree: Path,
    files: OrderedMapping[PurePosixPath, bytes],
) -> None:
    remove_stale(tree, files=files)
    for relative, data in files.items():
        copied = tree / relative
        if (
            file_task(copied.is_symlink)
            or not is_file(copied)
            or read_bytes(copied) != data
        ):
            file_task(copied.unlink, missing_ok=True)
            ensure_directory(copied.parent)
            _ = file_task(copied.write_bytes, data)
        mode = file_task((root / relative).stat).st_mode
        file_task(copied.chmod, mode & 0o7777)


def check_dependencies(root: Path, *, tree: Path) -> None:
    original = FrozenOrderedSet.of(replay_dependencies(root, locked=True))
    selectable = FrozenOrderedSet.of(replay_dependencies(tree, locked=False))
    settled(check_selector_dependencies(original, selectable=selectable))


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
        duration = timer()
        done = output(*command, cwd=self.tree, env=environment)
        observed = done.stderr if done.returncode else done.stdout
        return replay_result(
            done.returncode,
            output=observed.decode("utf-8", errors="replace"),
            case=case,
            seconds=duration(),
        )


@final
@stateful
class SelectableTree:
    build: Build
    frozen: FrozenInputs


def in_order[V](
    jobs: OrderedSequence[Callable[[], Logged[V]]],
    *,
    workers: int,
) -> Generator[V]:
    with ThreadPoolExecutor(workers) as pool:
        futures = FrozenList.of(pool.submit(job) for job in jobs)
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
    build: Build,
    *,
    ordinal: int,
    entry: Fault,
    baseline: Receipt,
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
    results: Iterator[Receipt | None],
    *,
    cases: Iterable[str],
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
    cases = FrozenOrderedSet.of(entry.case for entry in faults.values())
    baseline_jobs = FrozenList.of(
        partial(check_baseline, build, case=case) for case in cases
    )
    with closing(in_order(baseline_jobs, workers=workers)) as results:
        baselines = FrozenOrderedDict(
            source=until_missing(results, cases=cases)
        )
    check_phase(build.tree, frozen=frozen, phase="baseline phase")
    if unchecked := FrozenList.of(
        case for case in cases if case not in baselines
    ):
        first, *_ = unchecked
        return FrozenList(f"BASELINE FAILED {first}")
    fault_jobs = FrozenList.of(
        partial(
            check_fault, build, ordinal=ordinal, entry=entry, baseline=baseline
        )
        for ordinal, entry in faults.items()
        if (baseline := baselines.get(entry.case)) is not None
    )
    verdicts = FrozenList.of(in_order(fault_jobs, workers=workers))
    check_phase(build.tree, frozen=frozen, phase="fault phase")
    return FrozenList.of(failure for failure in verdicts if failure is not None)


def replay_environment(
    root: Path,
    *,
    environment: OrderedMapping[str, str] | None = None,
) -> Iterator[tuple[str, str]]:
    return (
        (
            name,
            str(resolved(root / value))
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
    environment: OrderedMapping[str, str] | None = None,
) -> V:
    settings = FrozenOrderedDict(
        source=replay_environment(root, environment=environment)
    )
    scratch = root / SELECTABLE
    ensure_directory(scratch)
    with text_output(scratch / "lock") as lock, locked_file(lock):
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
    duration = timer()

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
        workers = len(sched_getaffinity(0))
        return replay_selectable(
            selectable.build,
            faults=selected,
            frozen=selectable.frozen,
            workers=workers,
        )

    focused = options.case is not None or options.name is not None
    with FOCUSED.set(focused):
        failures = builder(root, inputs=inputs, loaded=loaded, use=replay)
    return show_results(
        failures,
        count=len(selected),
        elapsed=duration(),
        focused=focused,
    )


def show_results(
    failures: OrderedSequence[str],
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
    duration = timer()
    status = builder(root, inputs=inputs, loaded=loaded, use=built)
    elapsed = duration()
    shown(timing("selectable build", seconds=elapsed))
    return status


@final
@record
class Validate:
    command: Annotated[
        Literal["validate"],
        Help(text="validate the manifest without running replay"),
    ]


@final
@record
class RuleCoverage:
    command: Annotated[
        Literal["rule-coverage"],
        Help(
            text="report every catalogue rule using logs from reviewed runs of this roster"
        ),
    ]
    logs: Annotated[FrozenList[Path], Positional(metavar="LOG")] = FrozenList[
        Path
    ]()


@final
@record
class ListCases:
    query: Annotated[
        str, Positional(text="part of a case ID, rule or fault name")
    ] = ""


def fault_arguments(arguments: Iterable[str]) -> Arguments:
    parser = standards_cli.arguments.build(
        Arguments,
        program="run faults",
        description="Check replay fault detection and restoration in one selectable build.",
    )
    parsed = parser.parse(arguments)
    if parsed.action is not None and (
        parsed.case is not None or parsed.name is not None
    ):
        parser.program.error("build cannot be combined with --case or --name")
    return parsed


def validated(root: Path, *, raw: bytes) -> tuple[Manifest, Coverage]:
    loaded = fault_manifest(raw.decode())
    known = coverage_inputs(root)
    settled(validate_coverage(known, faults=loaded.faults))
    anchored = file_task(sources, root, loaded=loaded)
    _ = settled(validate_anchors(loaded.faults, sources=anchored))
    return loaded, known


def run(arguments: OrderedSequence[str], *, root: Path) -> int:
    parser = standards_cli.arguments.build(
        Validate | RuleCoverage,
        program="check-mutants",
        description="Check the replay fault manifest and report its rule coverage.",
    )
    parsed = parser.parse(arguments)
    raw = read_bytes(root / MANIFEST)
    loaded, known = validated(root, raw=raw)
    if parsed.command == "rule-coverage":
        logs = FrozenList.of(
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
    environment: OrderedMapping[str, str],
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


def list_cases(arguments: OrderedSequence[str], *, root: Path = ROOT) -> int:
    parser = standards_cli.arguments.build(
        ListCases,
        program="run list",
        description="List replay cases and their assigned faults.",
    )
    options = parser.parse(arguments)
    loaded = fault_manifest(read_bytes(root / MANIFEST).decode())
    catalog = repository_data.index(root / INDEX)
    matches = FrozenList.of(
        scenarios(
            catalog,
            faults=loaded.faults,
            query=options.query,
        )
    )
    if not matches:
        parser.program.error(f"no matches for {options.query!r}")
    shown("\n".join(matches))
    return 0


def faults(arguments: OrderedSequence[str], *, root: Path = ROOT) -> int:
    parsed = fault_arguments(arguments)
    if parsed.action == "build":
        inputs, loaded = prepared(root)
        return build_selectable(root, inputs=inputs, loaded=loaded)

    def replay(environment: OrderedMapping[str, str]) -> int:
        return replay_faults(root, environment=environment, selection=parsed)

    return supplied(replay)


def main() -> int:
    return run(FrozenList.of(sys.argv[1:]), root=ROOT)
