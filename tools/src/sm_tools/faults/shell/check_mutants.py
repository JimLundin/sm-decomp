import argparse
import contextlib
import fcntl
import functools
import json
import os
import re
import signal
import sys
import time
import tomllib
from collections.abc import (
    Callable,
    Generator,
    Iterable,
    Iterator,
    Mapping,
    Sequence,
)
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Annotated, Literal

import msgspec
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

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
from sm_tools.shell import process, repository_data
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.engine_runner import (
    messages,
    reported_executable,
    workspace_packages,
)
lazy from sm_tools.repository.core.cargo_graph import Resolved

REPLAY_PACKAGES = FrozenOrderedSet(("verify",))
REPLAY_EDGES = FrozenOrderedSet(("normal", "build"))
REPLAY_CRASH_SIGNALS = (
    signal.SIGSEGV,
    signal.SIGABRT,
    signal.SIGILL,
    signal.SIGBUS,
    signal.SIGFPE,
)
CRASHES = FrozenList((
    RUST_PANIC,
    *(-number for number in REPLAY_CRASH_SIGNALS),
))
SELECTOR_VARIABLES = ("GAMMA_ACTIVE", "GAMMA_REACH")
REPLAY_SOURCES = ("SM_ROM", "SM_CACHE", "SM_AUDIO_NATIVE")

type Listing = Callable[[Path], FrozenOrderedSet[Path]]


class FaultRow(msgspec.Struct, forbid_unknown_fields=True):
    name: Annotated[str, msgspec.Meta(min_length=1)]
    responsibility: str
    file: str
    before: str
    after: str
    case: str
    rule: str | None = None


class FaultDocument(msgspec.Struct, frozen=True):
    fault: Annotated[Sequence[FaultRow], msgspec.Meta(min_length=1)]
    runtime_callers: Mapping[
        str,
        Annotated[
            Sequence[Annotated[str, msgspec.Meta(min_length=1)]],
            msgspec.Meta(min_length=1),
        ],
    ] = FrozenOrderedDict[str, Sequence[str]]()


class ReplayOutcome(msgspec.Struct, frozen=True):
    status: str


class ReplayCaseRow(msgspec.Struct, frozen=True):
    id: str
    outcome: ReplayOutcome


class ReplayReceipt(msgspec.Struct, frozen=True):
    format: Literal[1]
    cases: Annotated[
        Sequence[ReplayCaseRow], msgspec.Meta(min_length=1, max_length=1)
    ]


class RawReceipt(msgspec.Struct, frozen=True):
    cases: Sequence[Mapping[str, object]]


PLAYED_STATUS = re.compile(r"(?: stop=At\(|^replay: played: )(\w+) ")
WORD_START = re.compile(r"(?<!^)(?=[A-Z])")


def fault_manifest(source: str) -> Manifest:
    try:
        data = msgspec.convert(
            tomllib.loads(source), type=FaultDocument, strict=True
        )
        roster = FrozenList(
            Fault(
                row.name,
                row.responsibility,
                row.file,
                row.before,
                row.after,
                row.case,
                row.rule,
            )
            for row in data.fault
        )
        callers = FrozenOrderedDict(
            (path, FrozenList(names))
            for path, names in data.runtime_callers.items()
        )
        return manifest(roster, callers)
    except ValueError as error:
        message = f"{MANIFEST}: {error}"
        raise ValueError(message) from error


def receipt_of(observed: Mapping[str, object], status: str) -> Receipt:
    return Receipt(
        json.dumps(observed, sort_keys=True, separators=(",", ":")),
        status,
        observed.get("outcome") == {"status": "pass"},
    )


def played_receipt(output: str, case: str) -> Receipt | None:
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
    status = "other"
    if " stop=End " in line:
        status = "pass"
    elif found := PLAYED_STATUS.search(line):
        status = WORD_START.sub("-", found[1]).lower()
    return receipt_of(
        {"id": case, "report": line, "outcome": {"status": status}}, status
    )


def receipt(output: str, case: str) -> Receipt | None:
    if case.startswith(PLAYED):
        return played_receipt(output, case)
    for prefix in ("format = 1", "replay: format = 1"):
        start = output.find(prefix)
        if start < 0:
            continue
        try:
            parsed = tomllib.loads(output[start:].removeprefix("replay: "))
            [observed] = msgspec.convert(
                parsed, type=ReplayReceipt, strict=True
            ).cases
            [raw] = msgspec.convert(parsed, type=RawReceipt, strict=True).cases
        except ValueError:
            continue
        if observed.id == case:
            return receipt_of(raw, observed.outcome.status)
    return None


class Arguments(argparse.Namespace):
    command: str | None = None
    logs: Sequence[Path] = ()


def tracked_inputs(root: Path) -> FrozenOrderedSet[Path]:
    listed = process.checked(
        ("git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"),
        cwd=root,
    )
    return FrozenOrderedSet(
        root / os.fsdecode(name) for name in listed.split(b"\0") if name
    )


def scratch_files(tree: Path) -> FrozenOrderedSet[Path]:
    return FrozenOrderedSet(
        Path(directory, name)
        for directory, _, names in os.walk(tree)
        for name in names
    )


def file_bytes(path: Path) -> bytes | None:
    return path.read_bytes() if path.exists() else None


@dataclass(frozen=True, slots=True)
class FrozenInputs:
    files: FrozenOrderedDict[Path, bytes | None]
    listing: Listing = tracked_inputs

    def check(self, root: Path) -> str:
        started = time.perf_counter()
        current = FrozenOrderedDict(
            (path, file_bytes(path)) for path in self.files
        )
        check_inputs(self.files, self.listing(root), current)
        return timing("input-check", time.perf_counter() - started)


def capture(root: Path, listing: Listing = tracked_inputs) -> FrozenInputs:
    return FrozenInputs(
        FrozenOrderedDict((path, file_bytes(path)) for path in listing(root)),
        listing,
    )


def cargo(environment: Mapping[str, str] = os.environ) -> str:
    return environment.get("CARGO", "cargo")


def build_executable(
    root: Path,
    *,
    target: Path,
    faults: Sequence[Fault] = (),
    environment: Mapping[str, str] = os.environ,
) -> Path:
    started = time.perf_counter()
    command = (
        cargo(environment),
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
    built = process.run(command, cwd=root)
    elapsed = time.perf_counter() - started
    print(timing("compilation", elapsed), flush=True)
    report = messages(built.stdout.decode("utf-8", errors="replace"))
    if built.status:
        errors = FrozenList(
            row for row in report if isinstance(row, BuildError)
        )
        sources = FrozenOrderedDict(
            (error.file, (root / error.file).read_bytes())
            for error in errors
            if error.file and (root / error.file).is_file()
        )
        for error in errors:
            print(named_error(error, sources, faults), file=sys.stderr)
        raise process.CommandError(command, built.status)
    packages = workspace_packages(root, cargo(environment))
    match packages.get(root.resolve() / "crates/verify"):
        case str() as verify:
            requested = CargoTarget(verify, "replay", "bin", test=False)
        case _:
            message = "the workspace has no verify package"
            raise ValueError(message)
    return reported_executable(root, report, requested)


def replay_result(
    status: int, output: str, case: str, seconds: float
) -> Replay:
    return Replay(status, receipt(output, case), seconds)


def run_case(
    root: Path, case: str, executable: Path, environment: Mapping[str, str]
) -> Replay:
    command = replay_command(case, str(executable), environment)
    started = time.perf_counter()
    done = process.run(command, cwd=root, environment=environment)
    return replay_result(
        done.status, done.output(), case, time.perf_counter() - started
    )


def described(package: Resolved) -> str:
    folder = f" ({package.path})" if package.path is not None else ""
    features = ",".join(package.features)
    return f"{package.name} v{package.version}{folder} [{features}]"


def replay_dependencies(tree: Path, *, locked: bool) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        map(
            described,
            closure(graph(tree, locked=locked), REPLAY_PACKAGES, REPLAY_EDGES),
        )
    )


def coverage_inputs(root: Path) -> Coverage:
    return coverage(
        repository_data.index(root / INDEX),
        repository_data.baseline(root / BASELINE),
        catalogue_rules(catalogue_specs(root)),
    )


def catalogue_specs(root: Path) -> FrozenOrderedDict[str, str]:
    domains = repository_data.domains(root / DOMAINS)
    specs = (root / BEHAVIOURS / f"{domain}.md" for domain in domains)
    return FrozenOrderedDict(
        (str(spec), spec.read_text(encoding="utf-8")) for spec in specs
    )


def resolved_source(root: Path, source: str) -> Path:
    return owned_source(
        (root / source_path(source)).resolve(),
        FrozenList(
            (root / adapter.parent).resolve() / adapter.name
            for adapter in ADAPTERS
        ),
        FrozenList((root / folder).resolve() for folder in OWNER_FOLDERS),
    )


def sources(root: Path, loaded: Manifest) -> FrozenOrderedDict[str, bytes]:
    for file in loaded.callers:
        _ = resolved_source(root, file)
    return FrozenOrderedDict(
        (entry.file, resolved_source(root, entry.file).read_bytes())
        for entry in loaded.faults
    )


def selectable_files(
    root: Path, inputs: FrozenInputs, loaded: Manifest
) -> FrozenOrderedDict[PurePosixPath, bytes]:
    files = FrozenOrderedDict(
        (PurePosixPath(path.relative_to(root)), data)
        for path, data in inputs.files.items()
        if data is not None
    )
    syntax = FrozenOrderedDict(
        (file, rust.parse(source_bytes(files, source_path(file))))
        for file in instrumented_files(loaded)
    )
    return selectable_sources(files, syntax, loaded)


def remove_stale(tree: Path, files: Mapping[PurePosixPath, bytes]) -> None:
    for directory, _, names in os.walk(tree, topdown=False):
        folder = Path(directory)
        for name in names:
            if PurePosixPath((folder / name).relative_to(tree)) not in files:
                (folder / name).unlink()
        if folder != tree and not any(folder.iterdir()):
            folder.rmdir()


def sync_tree(
    root: Path, tree: Path, files: Mapping[PurePosixPath, bytes]
) -> None:
    remove_stale(tree, files)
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


def check_dependencies(root: Path, tree: Path) -> None:
    check_selector_dependencies(
        replay_dependencies(root, locked=True),
        replay_dependencies(tree, locked=False),
    )


@dataclass(frozen=True, slots=True)
class Build:
    tree: Path
    executable: Path
    environment: Mapping[str, str]
    replay_case: Callable[[Path, str, Path, Mapping[str, str]], Replay] = (
        run_case
    )


def in_order[V](
    jobs: Sequence[Callable[[], Logged[V]]], workers: int
) -> Generator[V]:
    with ThreadPoolExecutor(workers) as pool:
        futures = FrozenList(pool.submit(job) for job in jobs)
        try:
            for future in futures:
                done = future.result()
                for line in done.lines:
                    print(line, flush=True)
                yield done.value
        finally:
            pool.shutdown(cancel_futures=True)


def check_baseline(build: Build, case: str) -> Logged[Receipt | None]:
    replay = build.replay_case(
        build.tree, case, build.executable, build.environment
    )
    return baseline_verdict(case, replay)


def check_fault(
    build: Build, ordinal: int, entry: Fault, baseline: Receipt
) -> Logged[str | None]:
    selected = {**build.environment, "GAMMA_ACTIVE": str(ordinal)}
    faulty = build.replay_case(
        build.tree, entry.case, build.executable, selected
    )
    restored = build.replay_case(
        build.tree, entry.case, build.executable, build.environment
    )
    return fault_verdict(entry, faulty, restored, baseline, CRASHES)


def check_phase(tree: Path, frozen: FrozenInputs, phase: str) -> None:
    try:
        print(frozen.check(tree), flush=True)
    except ValueError as error:
        message = f"{phase}: {error}"
        raise ValueError(message) from error


def until_missing(results: Iterable[Receipt | None]) -> Iterator[Receipt]:
    for result in results:
        if result is None:
            return
        yield result


def replay_selectable(
    build: Build, faults: Sequence[Fault], frozen: FrozenInputs, workers: int
) -> FrozenList[str]:
    cases = FrozenList(FrozenOrderedSet(entry.case for entry in faults))
    baseline_jobs = FrozenList(
        functools.partial(check_baseline, build, case) for case in cases
    )
    with contextlib.closing(in_order(baseline_jobs, workers)) as results:
        found = FrozenList(until_missing(results))
    baselines = FrozenOrderedDict(zip(cases, found, strict=False))
    check_phase(build.tree, frozen, "baseline phase")
    unchecked = FrozenList(case for case in cases if case not in baselines)
    if unchecked:
        first, *_ = unchecked
        return FrozenList((f"BASELINE FAILED {first}",))
    fault_jobs = FrozenList(
        functools.partial(check_fault, build, ordinal, entry, baseline)
        for ordinal, entry in enumerate(faults, 1)
        if (baseline := baselines.get(entry.case)) is not None
    )
    verdicts = FrozenList(in_order(fault_jobs, workers))
    check_phase(build.tree, frozen, "fault phase")
    return FrozenList(failure for failure in verdicts if failure is not None)


def replay_environment(root: Path) -> FrozenOrderedDict[str, str]:
    inherited = FrozenOrderedDict(
        (name, value)
        for name, value in os.environ.items()
        if name not in SELECTOR_VARIABLES
    )
    resolved = FrozenOrderedDict(
        (name, str((root / value).resolve()))
        for name in REPLAY_SOURCES
        if (value := inherited.get(name))
    )
    return inherited | resolved


def selectable_build[V](
    root: Path,
    inputs: FrozenInputs,
    loaded: Manifest,
    use: Callable[[Build, FrozenInputs], V],
) -> V:
    environment = replay_environment(root)
    scratch = root / SELECTABLE
    scratch.mkdir(parents=True, exist_ok=True)
    with (scratch / "lock").open("w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        tree = scratch / "source"
        sync_tree(root, tree, selectable_files(root, inputs, loaded))
        print(inputs.check(root), flush=True)
        check_dependencies(root, tree)
        frozen = capture(tree, scratch_files)
        executable = build_executable(
            tree, target=scratch / "build", faults=loaded.faults
        )
        print(frozen.check(tree), flush=True)
        used = use(Build(tree, executable, environment), frozen)
        print(inputs.check(root), flush=True)
    return used


def run_selectable(
    root: Path,
    inputs: FrozenInputs,
    loaded: Manifest,
    *,
    builder: Callable[
        [
            Path,
            FrozenInputs,
            Manifest,
            Callable[[Build, FrozenInputs], FrozenList[str]],
        ],
        FrozenList[str],
    ] = selectable_build,
) -> int:
    started = time.perf_counter()

    def replay(build: Build, frozen: FrozenInputs) -> FrozenList[str]:
        return replay_selectable(
            build, loaded.faults, frozen, len(os.sched_getaffinity(0))
        )

    failures = builder(root, inputs, loaded, replay)
    elapsed = time.perf_counter() - started
    print(
        timing(f"selectable faults={len(loaded.faults)}", elapsed), flush=True
    )
    if failures:
        print(failed_line(failures), flush=True)
    return 1 if failures else 0


def built(_build: Build, _frozen: FrozenInputs) -> int:
    return 0


def build_selectable(root: Path, inputs: FrozenInputs, loaded: Manifest) -> int:
    started = time.perf_counter()
    status = selectable_build(root, inputs, loaded, built)
    elapsed = time.perf_counter() - started
    print(timing("selectable build", elapsed), flush=True)
    return status


def parser() -> argparse.ArgumentParser:
    made = argparse.ArgumentParser(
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


def faults_parser() -> argparse.ArgumentParser:
    made = argparse.ArgumentParser(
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


def validated(root: Path, raw: bytes) -> tuple[Manifest, Coverage]:
    loaded = fault_manifest(raw.decode())
    known = coverage_inputs(root)
    validate_coverage(known, loaded.faults)
    anchored = sources(root, loaded)
    validate_anchors(loaded.faults, anchored)
    return loaded, known


def run(arguments: Sequence[str], root: Path) -> int:
    parsed = parser().parse_args(arguments, namespace=Arguments())
    raw = (root / MANIFEST).read_bytes()
    loaded, known = validated(root, raw)
    if parsed.command == "rule-coverage":
        logs = FrozenList(
            log.read_text(encoding="utf-8") for log in parsed.logs
        )
        print("\n".join(rule_coverage(known.rules, loaded.faults, logs)))
    return 0


def prepared(root: Path) -> tuple[FrozenInputs, Manifest]:
    raw = (root / MANIFEST).read_bytes()
    loaded, _ = validated(root, raw)
    inputs = capture(root)
    if inputs.files.get(root / MANIFEST) != raw:
        message = "fault manifest changed during validation"
        raise ValueError(message)
    return inputs, loaded


def replay_faults(
    root: Path,
    *,
    environment: Mapping[str, str] = os.environ,
    select: Callable[[Path, FrozenInputs, Manifest], int] = run_selectable,
) -> int:
    if status := check_cache(environment.get("SM_CACHE"), root):
        return status
    return select(root, *prepared(root))


def faults(arguments: Sequence[str], root: Path = ROOT) -> int:
    parsed = faults_parser().parse_args(arguments, namespace=Arguments())
    if parsed.command == "build":
        return build_selectable(root, *prepared(root))
    return supplied(lambda: replay_faults(root))


def main() -> int:
    return run(sys.argv[1:], ROOT)
