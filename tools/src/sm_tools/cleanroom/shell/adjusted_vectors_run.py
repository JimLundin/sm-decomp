import functools
import json
import os
import re
import sys
import tomllib
from concurrent.futures import ProcessPoolExecutor
from datetime import date, datetime, time
from pathlib import Path
from typing import Annotated, NotRequired, TypedDict, cast
lazy from collections.abc import Callable, Mapping, Sequence

import msgspec
from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.cleanroom.core.adjusted_vectors_run import (
    CLEAN_CRATES,
    HELP,
    LIBTEST_FAILED,
    NAME,
    OWNERS_FOLDER,
    PROBE_SUFFIX,
    PROBE_TESTS,
    SPECS,
    USAGE,
    VECTOR_FILE,
    VECTORS,
    Candidate,
    CannotProbeError,
    Domain,
    Owners,
    RunProbe,
    Verdict,
    Verdicts,
    check_owners,
    completed_test,
    crate_of,
    missing,
    owners_line,
    parameter_entries,
    report,
    step,
    test_command,
    without_vector_file,
)
from sm_tools.core.engine_runner import BuildContext, BuildRequest, CargoTarget
from sm_tools.shell import engine_runner, process, run_context
from sm_tools.shell.engine_runner import Job, JobResult

RULES_TABLE = "[vector.rules]"
VECTOR_TABLE = "[[vector]]"
INLINE_RULES = re.compile(r"rules\s*=")
VECTOR_ID = re.compile(r'^(id\s*=\s*)"[^"]*"')
SELECTION = r"\A[A-Za-z_][A-Za-z_0-9]*(?:::[A-Za-z_][A-Za-z_0-9]*)*\Z"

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
    rules: Mapping[str, object]


class VectorDocument(TypedDict):
    vector: NotRequired[Sequence[VectorRow]]


def vectors(text: str) -> FrozenList[TomlTable]:
    rows = parsed(text, "the vector file").get("vector", [])
    try:
        return FrozenList(
            cast(
                "list[TomlTable]",
                msgspec.convert(
                    rows, type=list[dict[str, object]], strict=True
                ),
            )
        )
    except msgspec.ValidationError as error:
        message = f"the vector file: {error}"
        raise CannotProbeError(message) from error


def candidates(text: str) -> FrozenList[Candidate]:
    try:
        document = msgspec.convert(
            parsed(text, "the vector file"), type=VectorDocument, strict=True
        )
    except msgspec.ValidationError as error:
        message = f"the vector file: {error}"
        raise CannotProbeError(message) from error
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
    start = starts[index]
    end = next(
        (n for n in range(start + 1, len(lines)) if lines[n].startswith("[[")),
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
    if isinstance(value, dict):
        members = ", ".join(
            json.dumps(key) + " = " + inline_toml(item)
            for key, item in value.items()
        )
        return "{ " + members + " }"
    if isinstance(value, list):
        return "[" + ", ".join(inline_toml(item) for item in value) + "]"
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int | float):
        return repr(value)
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
    return cast(
        "TomlTable",
        msgspec.convert(
            row.get("rules", {}), type=dict[str, object], strict=True
        ),
    )


def remaining_rules(
    candidate: Candidate, row: TomlTable, removed: FrozenOrderedSet[str] | None
) -> TomlTable:
    rules = rules_of(row)
    for rule in removed if removed is not None else FrozenList(rules):
        if rule not in rules:
            message = f"{candidate.id}: unknown override {rule}"
            raise CannotProbeError(message)
        del rules[rule]
    return rules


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
    ids = FrozenList(row.get("id") for row in rows)
    if len(FrozenOrderedSet(ids)) != len(ids) or probe_id in ids:
        message = f"{candidate.id}: vector ids must stay unique"
        raise CannotProbeError(message)
    row = rows[candidate.index]
    if row.get("id") != candidate.id:
        message = f"{candidate.id}: candidate doesn't identify its vector"
        raise CannotProbeError(message)
    start, end = block_bounds(text, candidate.index)
    every_line = text.splitlines()
    lines = FrozenList(every_line[start:end])
    rules = rules_of(row)
    if not keep_rules:
        rules = remaining_rules(candidate, row, remove_rules)
        stripped = without_rules(lines)
        lines = (
            FrozenList((
                stripped[0],
                f"rules = {inline_toml(rules)}",
                *stripped[1:],
            ))
            if rules
            else stripped
        )
    probed = (
        "\n".join((
            *every_line[:start],
            *renamed(lines, probe_id),
            *every_line[end:],
        ))
        + "\n"
    )
    expected = {**row, "id": probe_id}
    if not keep_rules:
        if rules:
            expected["rules"] = rules
        else:
            del expected["rules"]
    expected_rows: list[TomlValue] = [*rows]
    expected_rows[candidate.index] = expected
    if cast("TomlTable", tomllib.loads(probed)) != {
        **original,
        "vector": expected_rows,
    }:
        message = (
            f"{candidate.id}: replacement changes the case or unrelated content"
        )
        raise CannotProbeError(message)
    return probed


class OwnerDocument(TypedDict):
    owners: Mapping[str, Sequence[str]]


class SelectionDocument(TypedDict):
    tests: NotRequired[
        Mapping[str, Annotated[str, msgspec.Meta(pattern=SELECTION)]]
    ]


def rule_owners(text: str | None, domain: str, *, required: bool) -> Owners:
    if text is None:
        if not required:
            return FrozenOrderedDict()
        message = f"{domain}: missing reviewed rule ownership"
        raise CannotProbeError(message)
    try:
        data = msgspec.convert(
            parsed(text, f"{domain}: {domain}.toml"),
            type=OwnerDocument,
            strict=True,
        )
    except msgspec.ValidationError as error:
        message = f"{domain}.toml: {error}"
        raise CannotProbeError(message) from error
    return FrozenOrderedDict(
        (rule, FrozenOrderedSet(names))
        for rule, names in data["owners"].items()
    )


def selections(metadata: bytes | None) -> Mapping[str, str]:
    try:
        document = msgspec.convert(
            tomllib.loads(metadata.decode()) if metadata is not None else {},
            type=SelectionDocument,
            strict=True,
        )
        tests = document.get("tests", {})
    except ValueError as error:
        message = f"{PROBE_TESTS}: {error}"
        raise CannotProbeError(message) from error
    return FrozenOrderedDict(tests)


def linked(text: str) -> bool:
    return any(
        isinstance(rows, list)
        and any(isinstance(row, dict) and "base" in row for row in rows)
        for rows in parsed(text, "the vector file").values()
    )


def probe_test(metadata: bytes | None, domain: str, text: str) -> str | None:
    selected = selections(metadata).get(domain)
    if linked(text) and selected is None:
        message = f"{domain}: linked vectors need a reviewed direct-vector test"
        raise CannotProbeError(message)
    return selected


def prove(
    text: str,
    entries: Sequence[str],
    owners: Owners,
    run: Callable[[str], bool],
) -> Verdicts:
    found_candidates = candidates(text)
    answers: list[bool] = []
    while isinstance(
        found := step(found_candidates, entries, owners, FrozenList(answers)),
        RunProbe,
    ):
        probed = (
            text
            if found.candidate is None
            else probe(
                text,
                found.candidate,
                keep_rules=found.remove_rules is None,
                remove_rules=found.remove_rules,
            )
        )
        answers.append(run(probed))
    return found


def test_target(crate: str, root: Path, package: str) -> CargoTarget:
    tests = root / CLEAN_CRATES / crate / "tests"
    dedicated = (tests / "vectors.rs").is_file() or (
        tests / "vectors/main.rs"
    ).is_file()
    if dedicated:
        return CargoTarget(package, "vectors", "test", test=True)
    return CargoTarget(package, crate.replace("-", "_"), "lib", test=True)


def passes(
    executable: Path,
    cwd: Path,
    selection: str | None,
    vector_file: Path | None = None,
) -> bool:
    env = dict(without_vector_file(os.environ))
    if vector_file is not None:
        env[VECTOR_FILE] = str(vector_file)
    try:
        result = process.run(
            test_command(str(executable), selection), cwd=cwd, environment=env
        )
    except OSError as error:
        message = "the test runner could not be launched"
        raise CannotProbeError(message) from error
    return completed_test(
        result.stdout, result.status, LIBTEST_FAILED, selection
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


def rule_owners_text(root: Path, name: str) -> str | None:
    return text_if_file(root / OWNERS_FOLDER / f"{name}.toml")


def probe_tests(root: Path) -> bytes | None:
    path = root / PROBE_TESTS
    return path.read_bytes() if path.is_file() else None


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
    selected = probe_test(probe_tests(root), name, text)
    reviewed = rule_owners(
        rule_owners_text(root, name), name, required=bool(found)
    )
    return Domain(
        name, parameter_entries(spec), text, reviewed, selected, found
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
            check_owners(found.candidates, found.entries, found.owners)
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


def check_domains(root: Path, names: Sequence[str]) -> int:
    if not names:
        return 0
    root = root.resolve()
    loaded = FrozenList(load(root, name) for name in names)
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
                    found.crate,
                    root,
                    packages[root / CLEAN_CRATES / found.crate],
                ),
            )
            for found in loaded
        )
    except (
        KeyError,
        OSError,
        TypeError,
        ValueError,
        process.CommandError,
    ) as error:
        raise CannotProbeError(str(error)) from error

    results: list[int | CannotProbeError] = []

    def verify(
        available: Mapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        try:
            unproven = run_domains(
                root,
                loaded,
                FrozenList(available[request] for request in requests),
                scratch,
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
    result = results[0] if results else 0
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
            and (root / CLEAN_CRATES / crate_of(spec.stem)).is_dir()
        )
    )


def check_domain_owners(root: Path, name: str) -> None:
    found = load(root, name)
    try:
        check_owners(found.candidates, found.entries, found.owners)
    except CannotProbeError as error:
        message = f"{name}: {error}"
        raise CannotProbeError(message) from None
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


def run(arguments: Sequence[str], root: Path) -> int:
    if FrozenList(arguments) in HELP:
        print(USAGE)
        return 0
    first = arguments[0] if arguments else ""
    if first == "--missing":
        named = arguments[1:] or domains(root)
        try:
            return 1 if sum(missing_in(root, name) for name in named) else 0
        except CannotProbeError as error:
            return refuse(str(error))
    owners_only = first == "--owners"
    named = arguments[1:] if owners_only else arguments
    unproven = 0
    try:
        if owners_only:
            for name in named or domains(root):
                check_domain_owners(root, name)
        else:
            unproven = check_domains(root, named or domains(root))
    except CannotProbeError as error:
        return refuse(str(error))
    return 1 if unproven else 0


def run_vectors(arguments: Sequence[str]) -> int:
    return run(arguments, Path.cwd())


def main() -> int:
    return run(FrozenList(sys.argv[1:]), Path.cwd())
