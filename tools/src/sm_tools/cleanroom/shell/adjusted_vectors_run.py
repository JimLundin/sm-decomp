import functools
import json
import os
import re
import sys
import tomllib
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass
from datetime import date, datetime, time
from functools import partial
from pathlib import Path
from typing import Annotated, NotRequired, TypedDict, cast
lazy from collections.abc import Callable, Mapping, Sequence

import std.runtime
from pydantic import Field
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    tally,
)
from std.decode import validated
from std.effect import threaded
from std.result import Err, Ok
lazy from std.effect import Effect
lazy from std.result import Result

from sm_tools.cleanroom.core.adjusted_vectors_run import (
    CLEAN_CRATES,
    DOMAINS,
    HELP,
    LIBTEST_FAILED,
    NAME,
    OWNERS_FOLDER,
    PROBE_SUFFIX,
    SPECS,
    USAGE,
    VECTOR_FILE,
    VECTORS,
    Answer,
    Candidate,
    CannotProbe,
    Domain,
    Owners,
    Probes,
    RunProbe,
    Verdict,
    Verdicts,
    check_owners,
    completed_test,
    missing,
    owners_line,
    parameter_entries,
    report,
    test_command,
    verdicts,
    without_vector_file,
)
from sm_tools.core.engine_runner import BuildContext, BuildRequest, CargoTarget
from sm_tools.shell import engine_runner, process, repository_data, run_context
from sm_tools.shell.decoding import decoded
from sm_tools.shell.engine_runner import Job, JobResult

RULES_TABLE = "[vector.rules]"
VECTOR_TABLE = "[[vector]]"
INLINE_RULES = re.compile(r"rules\s*=")
VECTOR_ID = re.compile(r'^(id\s*=\s*)"[^"]*"')
SELECTION = r"\A[A-Za-z_][A-Za-z_0-9]*(?:::[A-Za-z_][A-Za-z_0-9]*)*\z"

type TomlValue = (
    str
    | bool
    | int
    | float
    | datetime
    | date
    | time
    | TomlTable
    | list[TomlValue]
)
type TomlTable = dict[str, TomlValue]


class CannotProbeError(Exception):
    def __init__(self, reason: str) -> None:
        super().__init__(reason)


def held[T](found: Result[T, CannotProbe]) -> T:
    match found:
        case Ok(value):
            return value
        case Err(refusal):
            raise CannotProbeError(refusal.reason)


def refusal(error: CannotProbeError) -> CannotProbe:
    return CannotProbe(str(error))


@functools.lru_cache(maxsize=2)
def parsed(text: str, what: str) -> TomlTable:
    try:
        return cast("TomlTable", tomllib.loads(text))
    except tomllib.TOMLDecodeError as error:
        message = f"{what} is not TOML: {error}"
        raise CannotProbeError(message) from None


class VectorRow(TypedDict, total=False):
    id: str
    entries: Sequence[str]
    rules: Mapping[str, TomlValue]


class VectorDocument(TypedDict):
    vector: NotRequired[Sequence[VectorRow]]


def converted[T](value: object, schema: type[T], origin: str) -> T:
    return decoded(validated(value, schema=schema), origin, CannotProbeError)


def vectors(text: str) -> FrozenList[TomlTable]:
    rows = parsed(text, "the vector file").get("vector", [])
    return FrozenList(converted(rows, list[TomlTable], "the vector file"))


def candidates(text: str) -> FrozenList[Candidate]:
    document = converted(
        parsed(text, "the vector file"), VectorDocument, "the vector file"
    )
    return FrozenList(
        Candidate(
            index,
            row.get("id", ""),
            FrozenOrderedSet(row.get("entries", [])),
            FrozenOrderedSet(row.get("rules", {})),
        )
        for index, row in enumerate(document.get("vector", []))
        if row.get("rules")
    )


def block_bounds(text: str, index: int) -> tuple[int, int]:
    lines = text.splitlines()
    starts = [
        n for n, line in enumerate(lines) if line.startswith(VECTOR_TABLE)
    ]
    (start,) = starts[index : index + 1]
    end = next(
        (
            n
            for n, line in enumerate(lines[start + 1 :], start + 1)
            if line.startswith("[[")
        ),
        len(lines),
    )
    return start, end


def in_rules_table(table: str) -> bool:
    return table == RULES_TABLE or table.startswith((
        "[vector.rules.",
        "[[vector.rules.",
    ))


def without_rules(lines: Sequence[str]) -> FrozenList[str]:
    kept: list[str] = []
    table = ""
    for line in lines:
        if line.startswith("["):
            table = line.strip()
        inline_rules = table == VECTOR_TABLE and INLINE_RULES.match(line)
        if in_rules_table(table) or inline_rules:
            continue
        kept.append(line)
    return FrozenList(kept)


def inline_toml(value: TomlValue) -> str:
    match value:
        case dict():
            members = ", ".join(
                json.dumps(key) + " = " + inline_toml(item)
                for key, item in value.items()
            )
            return "{ " + members + " }"
        case list():
            return "[" + ", ".join(inline_toml(item) for item in value) + "]"
        case str():
            return json.dumps(value, ensure_ascii=False)
        case bool():
            return "true" if value else "false"
        case int() | float():
            return repr(value)
        case _:
            message = "unsupported rule value"
            raise CannotProbeError(message)


def renamed(lines: Sequence[str], probe_id: str) -> FrozenList[str]:
    out: list[str] = []
    table = ""
    for line in lines:
        if line.startswith("["):
            table = line.strip()
        out.append(
            VECTOR_ID.sub(lambda m: f'{m.group(1)}"{probe_id}"', line)
            if table == VECTOR_TABLE
            else line
        )
    return FrozenList(out)


def rules_of(row: TomlTable) -> TomlTable:
    found = validated(row.get("rules", {}), schema=dict[str, TomlValue])
    return decoded(found, "the vector rules")


def remaining_rules(
    candidate: Candidate, row: TomlTable, removed: FrozenOrderedSet[str] | None
) -> TomlTable:
    rules = rules_of(row)
    dropped = removed if removed is not None else FrozenOrderedSet(rules)
    unknown = next((rule for rule in dropped if rule not in rules), None)
    if unknown is not None:
        message = f"{candidate.id}: unknown override {unknown}"
        raise CannotProbeError(message)
    return {key: value for key, value in rules.items() if key not in dropped}


def probed_row(
    rows: Sequence[TomlTable], candidate: Candidate, probe_id: str
) -> TomlTable:
    ids = FrozenList(row.get("id") for row in rows)
    if len(FrozenOrderedSet(ids)) != len(ids) or probe_id in ids:
        message = f"{candidate.id}: vector ids must stay unique"
        raise CannotProbeError(message)
    match rows[candidate.index : candidate.index + 1]:
        case (row,) if row.get("id") == candidate.id:
            return row
        case _:
            message = f"{candidate.id}: candidate doesn't identify its vector"
            raise CannotProbeError(message)


def with_rules(lines: Sequence[str], rules: TomlTable) -> FrozenList[str]:
    if not rules:
        return FrozenList(lines)
    head, *tail = lines
    return FrozenList((head, f"rules = {inline_toml(rules)}", *tail))


def expected_row(
    row: TomlTable, probe_id: str, rules: TomlTable, *, keep_rules: bool
) -> TomlTable:
    renamed_row: TomlTable = {**row, "id": probe_id}
    if keep_rules:
        return renamed_row
    kept = {key: value for key, value in renamed_row.items() if key != "rules"}
    return {**kept, "rules": rules} if rules else kept


@functools.lru_cache(maxsize=256)
def probe(
    text: str,
    candidate: Candidate,
    *,
    keep_rules: bool,
    remove_rules: FrozenOrderedSet[str] | None = None,
) -> str:
    original = parsed(text, "the vector file")
    rows = vectors(text)
    probe_id = candidate.id + PROBE_SUFFIX
    row = probed_row(rows, candidate, probe_id)
    start, end = block_bounds(text, candidate.index)
    every_line = text.splitlines()
    lines = FrozenList(every_line[start:end])
    rules = (
        rules_of(row)
        if keep_rules
        else remaining_rules(candidate, row, remove_rules)
    )
    if not keep_rules:
        lines = with_rules(without_rules(lines), rules)
    probed = (
        "\n".join((
            *every_line[:start],
            *renamed(lines, probe_id),
            *every_line[end:],
        ))
        + "\n"
    )
    index = candidate.index
    expected_rows: list[TomlValue] = [
        *rows[:index],
        expected_row(row, probe_id, rules, keep_rules=keep_rules),
        *rows[index + 1 :],
    ]
    if cast("TomlTable", tomllib.loads(probed)) != {
        **original,
        "vector": expected_rows,
    }:
        message = (
            f"{candidate.id}: replacement changes the case or unrelated content"
        )
        raise CannotProbeError(message)
    return probed


class ProbeSelection(TypedDict):
    test: Annotated[str, Field(pattern=SELECTION)]


class Reviewed(TypedDict):
    owners: Mapping[str, Sequence[str]]
    probe: NotRequired[ProbeSelection]


def reviewed(text: str | None, domain: str) -> Reviewed | None:
    return (
        converted(
            parsed(text, f"{domain}: {domain}.toml"), Reviewed, f"{domain}.toml"
        )
        if text is not None
        else None
    )


def rule_owners(
    document: Reviewed | None, domain: str, *, required: bool
) -> Owners:
    if document is None:
        if not required:
            return FrozenOrderedDict()
        message = f"{domain}: missing reviewed rule ownership"
        raise CannotProbeError(message)
    return FrozenOrderedDict(
        (rule, FrozenOrderedSet(names))
        for rule, names in document.get("owners", {}).items()
    )


def linked(text: str) -> bool:
    return any(
        isinstance(rows, list)
        and any(isinstance(row, dict) and "base" in row for row in rows)
        for rows in parsed(text, "the vector file").values()
    )


def probe_test(document: Reviewed | None, domain: str, text: str) -> str | None:
    probe = document.get("probe") if document is not None else None
    selected = probe.get("test") if probe is not None else None
    if linked(text) and selected is None:
        message = f"{domain}: linked vectors need a reviewed direct-vector test"
        raise CannotProbeError(message)
    return selected


@dataclass(frozen=True, slots=True)
class VectorFileProbes:
    text: str
    run: Callable[[str], bool]

    def answer(self, request: RunProbe) -> Effect[Answer, CannotProbe]:
        ran = partial(self.ran, request)
        return threaded(ran, catch=CannotProbeError).failing_as(refusal)

    def ran(self, request: RunProbe) -> Answer:
        candidate = request.candidate
        probed = (
            probe(
                self.text,
                candidate,
                keep_rules=request.remove_rules is None,
                remove_rules=request.remove_rules,
            )
            if candidate is not None
            else self.text
        )
        return Answer.PASSED if self.run(probed) else Answer.FAILED


def prove(
    text: str,
    entries: Sequence[str],
    owners: Owners,
    run: Callable[[str], bool],
) -> Verdicts:
    proof = verdicts(candidates(text), entries, owners)
    probes = Probes.provides(VectorFileProbes(text, run))
    return held(std.runtime.run(probes.provide(proof)))


def crate_of(root: Path, domain: str) -> str:
    try:
        crates = repository_data.model_crates(root / DOMAINS)
    except repository_data.RepositoryDataError as error:
        raise CannotProbeError(str(error)) from error
    return crates.get(domain, repository_data.own_crate(domain))


def test_target(
    domain: str, crate: str, root: Path, package: str
) -> CargoTarget:
    tests = root / CLEAN_CRATES / crate / "tests"
    own = repository_data.own_crate(domain)
    names = (f"{own}_vectors", *(("vectors",) if own == crate else ()))
    for name in names:
        if (tests / f"{name}.rs").is_file() or (
            tests / name / "main.rs"
        ).is_file():
            return CargoTarget(package, name, "test", test=True)
    return CargoTarget(package, crate.replace("-", "_"), "lib", test=True)


def passes(
    executable: Path,
    cwd: Path,
    selection: str | None,
    vector_file: Path | None = None,
) -> bool:
    chosen = {VECTOR_FILE: str(vector_file)} if vector_file is not None else {}
    env = {**without_vector_file(os.environ), **chosen}
    try:
        result = process.run(
            test_command(str(executable), selection), cwd=cwd, environment=env
        )
    except OSError as error:
        message = "the test runner could not be launched"
        raise CannotProbeError(message) from error
    return held(
        completed_test(result.stdout, result.status, LIBTEST_FAILED, selection)
    )


def file_runs(
    executable: Path, cwd: Path, selection: str | None, scratch: Path
) -> Callable[[str], bool]:
    vector_file = scratch / "vectors.toml"

    def run(text: str) -> bool:
        _ = vector_file.write_text(text, encoding="utf-8")
        return passes(executable, cwd, selection, vector_file)

    return run


def text_if_file(path: Path) -> str | None:
    return path.read_text(encoding="utf-8") if path.is_file() else None


def reviewed_text(root: Path, name: str) -> str | None:
    return text_if_file(root / OWNERS_FOLDER / f"{name}.toml")


def vector_candidates(text: str, path: Path) -> FrozenList[Candidate]:
    try:
        return candidates(text)
    except CannotProbeError as error:
        message = f"{path}: {error}"
        raise CannotProbeError(message) from error


def load(root: Path, name: str) -> Domain:
    spec = (root / SPECS / f"{name}.md").read_text(encoding="utf-8")
    path = root / VECTORS / f"{name}.toml"
    text = path.read_text(encoding="utf-8")
    found = vector_candidates(text, path)
    document = reviewed(reviewed_text(root, name), name)
    selected = probe_test(document, name, text)
    owners = rule_owners(document, name, required=bool(found))
    return Domain(
        name,
        parameter_entries(spec),
        text,
        owners,
        selected,
        found,
        crate_of(root, name),
    )


def verdicts_of(
    root: Path, name: str, cwd: Path, executable: Path, scratch: Path
) -> FrozenList[tuple[str, Verdict]]:
    loaded = load(root, name)
    scratch.mkdir()
    run = file_runs(executable, cwd, loaded.selected, scratch)
    try:
        found = prove(loaded.text, loaded.entries, loaded.owners, run)
    except CannotProbeError as error:
        message = f"{loaded.name}: {error}"
        raise CannotProbeError(message) from None
    return FrozenList(found.items())


def run_domains(
    root: Path,
    loaded: Sequence[Domain],
    executables: Sequence[Path],
    scratch: Path,
) -> int:
    cwds = FrozenList(root / CLEAN_CRATES / found.crate for found in loaded)
    with ProcessPoolExecutor() as pool:
        baselines = pool.map(passes, executables, cwds, [None] * len(loaded))
        for found, passed in zip(loaded, baselines, strict=True):
            if not passed:
                message = f"{found.name}: the vector test fails on the committed vectors"
                raise CannotProbeError(message)
        for found in loaded:
            held(check_owners(found.candidates, found.entries, found.owners))
        proofs = FrozenList(
            pool.submit(
                verdicts_of,
                root,
                found.name,
                cwd,
                executable,
                scratch / str(index),
            )
            for index, (found, cwd, executable) in enumerate(
                zip(loaded, cwds, executables, strict=True)
            )
        )
        unproven = 0
        for found, proof in zip(loaded, proofs, strict=True):
            done = report(found.name, FrozenOrderedDict(proof.result()))
            print("\n".join(done.lines))
            unproven += done.unproven
        return unproven


def package_of(packages: Mapping[Path, str], crate_dir: Path) -> str:
    match packages.get(crate_dir):
        case str() as package:
            return package
        case _:
            message = f"no workspace package at {crate_dir}"
            raise CannotProbeError(message)


def build_requests(
    root: Path, loaded: Sequence[Domain]
) -> FrozenList[BuildRequest]:
    target_dir = Path(
        os.environ.get("CARGO_TARGET_DIR")
        or os.environ.get("CARGO_BUILD_TARGET_DIR")
        or "target"
    )
    context = BuildContext(root, target_dir, "test")
    try:
        packages = engine_runner.workspace_packages(root)
        requests = FrozenList(
            BuildRequest(
                context,
                test_target(
                    found.name,
                    found.crate,
                    root,
                    package_of(packages, root / CLEAN_CRATES / found.crate),
                ),
            )
            for found in loaded
        )
    except (OSError, TypeError, ValueError, process.CommandError) as error:
        raise CannotProbeError(str(error)) from error
    counts = tally(requests)
    for found, request in zip(loaded, requests, strict=True):
        if counts.get(request, 0) > 1:
            message = (
                f"{found.name}: its vector test shares the target "
                f"{request.target.name} of {found.crate} with another domain"
            )
            raise CannotProbeError(message)
    return requests


def built(
    available: Mapping[BuildRequest, Path], requests: Sequence[BuildRequest]
) -> FrozenList[Path]:
    paths = FrozenList(available.get(request) for request in requests)
    present = FrozenList(path for path in paths if path is not None)
    if len(present) != len(paths):
        message = "a vector test build is missing"
        raise CannotProbeError(message)
    return present


def check_domains(root: Path, names: Sequence[str]) -> int:
    if not names:
        return 0
    root = root.resolve()
    loaded = FrozenList(load(root, name) for name in names)
    requests = build_requests(root, loaded)
    results: list[int | CannotProbeError] = []

    def verify(
        available: Mapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        try:
            unproven = run_domains(
                root, loaded, built(available, requests), scratch
            )
        except CannotProbeError as error:
            results.append(error)
            return JobResult("failed")
        results.append(unproven)
        return JobResult("failed" if unproven else "passed")

    try:
        receipt = run_context.execute(
            "vectors",
            FrozenList((Job(NAME, requests, verify),)),
            root=root,
            environment=os.environ,
            inputs={"domains": ",".join(names)},
        )
    except (OSError, ValueError, process.CommandError) as error:
        raise CannotProbeError(str(error)) from error
    result = next(iter(results), 0)
    if isinstance(result, CannotProbeError):
        raise result
    if not receipt.passed and not result:
        message = "the vector tests could not complete"
        raise CannotProbeError(message)
    return result


def domains(root: Path) -> FrozenList[str]:
    return FrozenList(
        sorted(
            spec.stem
            for spec in (root / SPECS).glob("*.md")
            if "." not in spec.stem
            and (root / VECTORS / f"{spec.stem}.toml").is_file()
            and (root / CLEAN_CRATES / crate_of(root, spec.stem)).is_dir()
        )
    )


def check_domain_owners(root: Path, name: str) -> None:
    found = load(root, name)
    match check_owners(found.candidates, found.entries, found.owners):
        case Err(refused):
            message = f"{name}: {refused.reason}"
            raise CannotProbeError(message)
        case Ok():
            print(owners_line(name))


def missing_in(root: Path, name: str) -> int:
    spec = root / SPECS / f"{name}.md"
    if not spec.is_file():
        message = f"no spec {spec}"
        raise CannotProbeError(message)
    path = root / VECTORS / f"{name}.toml"
    text = text_if_file(path) or ""
    found = missing(
        name, spec.read_text(encoding="utf-8"), vector_candidates(text, path)
    )
    print("\n".join(found.lines))
    return found.unproven


def refuse(error: str) -> int:
    print(f"{NAME}: {error}", file=sys.stderr)
    return 2


def checked(root: Path, mode: str, named: Sequence[str]) -> int:
    chosen = named or domains(root)
    match mode:
        case "--missing":
            return sum(missing_in(root, name) for name in chosen)
        case "--owners":
            for name in chosen:
                check_domain_owners(root, name)
            return 0
        case _:
            return check_domains(root, chosen)


def run(arguments: Sequence[str], root: Path) -> int:
    if FrozenList(arguments) in HELP:
        print(USAGE)
        return 0
    first, *rest = arguments or ("",)
    mode = first if first in {"--missing", "--owners"} else ""
    named = rest if mode else arguments
    try:
        return 1 if checked(root, mode, named) else 0
    except CannotProbeError as error:
        return refuse(str(error))


def run_vectors(arguments: Sequence[str]) -> int:
    return run(arguments, Path.cwd())


def main() -> int:
    return run(FrozenList(sys.argv[1:]), Path.cwd())
