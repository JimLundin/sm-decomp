import os
import re
import sys
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from itertools import accumulate, islice
from json import dumps
from pathlib import Path
from re import Match
from subprocess import CalledProcessError
from typing import (
    Annotated,
    Final,
    NotRequired,
    TypedDict,
    assert_never,
    final,
)
lazy from collections.abc import Callable, Generator, Iterable, Iterator

from std.codec import Toml, TomlValue, validated
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedCollection,
    OrderedMapping,
    OrderedSequence,
)
from std.record import record
from std.result import Err, Ok, Result, catching
from std.schema import Pattern

from sm_tools.core.cleanroom.adjusted_vectors_run import (
    CLEAN_CRATES,
    DOMAINS,
    HELP,
    LIBTEST_FAILED,
    NAME,
    OWNERS_FOLDER,
    PROBE_SUFFIX,
    USAGE,
    VECTOR_FILE,
    VECTORS,
    Asked,
    Candidate,
    CannotProbeError,
    Domain,
    Owners,
    Report,
    RunProbe,
    VectorId,
    Verdict,
    Verdicts,
    check_owners,
    completed_test,
    missing,
    owners_line,
    parameter_entries,
    questions,
    report,
    test_command,
    without_vector_file,
)
from sm_tools.core.engine_runner import (
    BuildContext,
    BuildRequest,
    CargoPackageId,
    CargoTarget,
)
from sm_tools.core.repository.data import RepositoryDataError
from sm_tools.shell.application import engine_runner, repository_data
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.engine_runner import Job, JobResult
from sm_tools.shell.application.io import (
    current_directory,
    file_task,
    is_directory,
    is_file,
    read_text,
    write_text,
)
from sm_tools.shell.application.process import output
from sm_tools.shell.application.repository.behaviours import spec_paths
from sm_tools.shell.interfaces import run_context

RULES_TABLE: Final = "[vector.rules]"
VECTOR_TABLE: Final = "[[vector]]"
INLINE_RULES: Final = re.compile(r"rules\s*=")
VECTOR_ID: Final = re.compile(r'^(id\s*=\s*)"[^"]*"')
SELECTION: Final = r"\A[A-Za-z_][A-Za-z_0-9]*(?:::[A-Za-z_][A-Za-z_0-9]*)*\z"

type TomlTable = OrderedMapping[str, TomlValue]


@lru_cache(maxsize=2)
def parsed(text: str, *, what: str) -> TomlTable:
    match found := Toml(FrozenOrderedDict[str, TomlValue]).parse(text):
        case Err():
            message = f"{what} is not TOML: {found.error.message}"
            raise CannotProbeError(message) from None
        case _:
            return found.value


class VectorRow(TypedDict, total=False, extra_items=TomlValue):
    id: VectorId
    entries: FrozenList[str]
    rules: FrozenOrderedDict[str, TomlValue]


class VectorDocument(TypedDict, extra_items=TomlValue):
    vector: NotRequired[FrozenList[VectorRow]]


def converted[T](value: object, schema: type[T], *, origin: str) -> T:
    return decoded(validated(value, schema), origin, refusal=CannotProbeError)


def vectors(text: str) -> FrozenList[TomlTable]:
    rows = parsed(text, what="the vector file").get("vector", ())
    return converted(
        rows,
        FrozenList[FrozenOrderedDict[str, TomlValue]],
        origin="the vector file",
    )


def candidates(text: str) -> OrderedSequence[Candidate]:
    document = converted(
        parsed(text, what="the vector file"),
        VectorDocument,
        origin="the vector file",
    )
    return FrozenList.of(
        Candidate(
            index=index,
            id=row.get("id", VectorId("")),
            entries=FrozenOrderedSet.of(row.get("entries", ())),
            rules=FrozenOrderedSet.of(rules),
        )
        for index, row in enumerate(document.get("vector", ()))
        if (rules := row.get("rules"))
    )


def block_bounds(text: str, *, index: int) -> tuple[int, int]:
    lines = text.splitlines()
    starts = (
        n for n, line in enumerate(lines) if line.startswith(VECTOR_TABLE)
    )
    message = f"missing vector table at index {index}"
    start = next(
        (line for ordinal, line in enumerate(starts) if ordinal == index), None
    )
    if start is None:
        raise ValueError(message)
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


def with_table(seen: tuple[str, str], line: str) -> tuple[str, str]:
    _, table = seen
    return line, line.strip() if line.startswith("[") else table


def tabled(lines: OrderedSequence[str]) -> Iterator[tuple[str, str]]:
    return islice(accumulate(lines, with_table, initial=("", "")), 1, None)


def without_rules(lines: OrderedSequence[str]) -> Iterator[str]:
    return (
        line
        for line, table in tabled(lines)
        if not in_rules_table(table)
        and not (table == VECTOR_TABLE and INLINE_RULES.match(line))
    )


def inline_toml(value: TomlValue) -> str:
    match value:
        case str():
            return dumps(value, ensure_ascii=False)
        case bool():
            return "true" if value else "false"
        case int() | float():
            return repr(value)
        case dict() | FrozenOrderedDict():
            members = ", ".join(
                dumps(key) + " = " + inline_toml(item)
                for key, item in value.items()
            )
            return "{ " + members + " }"
        case list() | tuple():
            return "[" + ", ".join(inline_toml(item) for item in value) + "]"
        case _:
            message = "unsupported rule value"
            raise CannotProbeError(message)


def renamed(lines: OrderedSequence[str], *, probe_id: str) -> Iterator[str]:
    def probed_id(match: Match[str]) -> str:
        return f'{match.group(1)}"{probe_id}"'

    return (
        VECTOR_ID.sub(probed_id, line) if table == VECTOR_TABLE else line
        for line, table in tabled(lines)
    )


def rules_of(row: TomlTable) -> FrozenOrderedDict[str, TomlValue]:
    rules = row.get("rules", FrozenOrderedDict[str, TomlValue]())
    return converted(
        rules,
        FrozenOrderedDict[str, TomlValue],
        origin="the vector rules",
    )


def remaining_rules(
    candidate: Candidate,
    *,
    row: TomlTable,
    removed: OrderedCollection[str] | None,
) -> OrderedMapping[str, TomlValue]:
    rules = rules_of(row)
    dropped = removed if removed is not None else FrozenOrderedSet.of(rules)
    unknown = next((rule for rule in dropped if rule not in rules), None)
    if unknown is not None:
        message = f"{candidate.id}: unknown override {unknown}"
        raise CannotProbeError(message)
    return FrozenOrderedDict.of_pairs(
        (key, value) for key, value in rules.items() if key not in dropped
    )


def probed_row(
    rows: OrderedSequence[TomlTable],
    *,
    candidate: Candidate,
    probe_id: str,
) -> TomlTable:
    ids = FrozenList.of(row.get("id") for row in rows)
    if len(FrozenOrderedSet.of(ids)) != len(ids) or probe_id in ids:
        message = f"{candidate.id}: vector ids must stay unique"
        raise CannotProbeError(message)
    match rows[candidate.index : candidate.index + 1]:
        case (row,) if row.get("id") == candidate.id:
            return row
        case _:
            message = f"{candidate.id}: candidate doesn't identify its vector"
            raise CannotProbeError(message)


def with_rules(
    lines: Iterable[str],
    *,
    rules: OrderedMapping[str, TomlValue],
) -> FrozenList[str]:
    if not rules:
        return FrozenList.of(lines)
    head, *tail = lines
    return FrozenList(head, f"rules = {inline_toml(rules)}", *tail)


def expected_row(
    row: TomlTable,
    *,
    probe_id: str,
    rules: OrderedMapping[str, TomlValue],
    keep_rules: bool,
) -> TomlTable:
    renamed_row = FrozenOrderedDict.of({**row, "id": probe_id})
    if keep_rules:
        return renamed_row
    kept = FrozenOrderedDict.of_pairs(
        (key, value) for key, value in renamed_row.items() if key != "rules"
    )
    return FrozenOrderedDict.of({**kept, "rules": rules}) if rules else kept


def same_but_rows(
    loaded: TomlTable,
    *,
    original: TomlTable,
    rows: OrderedSequence[TomlTable],
) -> bool:
    found = loaded.get("vector")
    return (
        FrozenOrderedDict(source=loaded.items())
        == FrozenOrderedDict.of({**original, "vector": found})
        and isinstance(found, list)
        and FrozenList.of(found) == FrozenList.of(rows)
    )


@lru_cache(maxsize=256)
def probe(
    text: str,
    *,
    candidate: Candidate,
    keep_rules: bool,
    remove_rules: OrderedCollection[str] | None = None,
) -> str:
    original = parsed(text, what="the vector file")
    rows = vectors(text)
    probe_id = candidate.id + PROBE_SUFFIX
    row = probed_row(rows, candidate=candidate, probe_id=probe_id)
    start, end = block_bounds(text, index=candidate.index)
    every_line = text.splitlines()
    block = FrozenList.of(every_line[start:end])
    rules = (
        rules_of(row)
        if keep_rules
        else remaining_rules(candidate, row=row, removed=remove_rules)
    )
    lines = (
        block if keep_rules else with_rules(without_rules(block), rules=rules)
    )
    probed = (
        "\n".join((
            *every_line[:start],
            *renamed(lines, probe_id=probe_id),
            *every_line[end:],
        ))
        + "\n"
    )
    index = candidate.index
    expected_rows = FrozenList(
        *rows[:index],
        expected_row(
            row, probe_id=probe_id, rules=rules, keep_rules=keep_rules
        ),
        *rows[index + 1 :],
    )
    if not same_but_rows(
        parsed(probed, what="the probe"), original=original, rows=expected_rows
    ):
        message = (
            f"{candidate.id}: replacement changes the case or unrelated content"
        )
        raise CannotProbeError(message)
    return probed


class ProbeSelection(TypedDict, extra_items=TomlValue):
    test: Annotated[str, Pattern(regex=SELECTION)]


class Reviewed(TypedDict, extra_items=TomlValue):
    owners: FrozenOrderedDict[str, FrozenList[str]]
    probe: NotRequired[ProbeSelection]


def reviewed(text: str | None, *, domain: str) -> Reviewed | None:
    return (
        converted(
            parsed(text, what=f"{domain}: {domain}.toml"),
            Reviewed,
            origin=f"{domain}.toml",
        )
        if text is not None
        else None
    )


def rule_owners(
    document: Reviewed | None,
    *,
    domain: str,
    required: bool,
) -> OrderedMapping[str, FrozenOrderedSet[str]]:
    if document is None:
        if not required:
            return FrozenOrderedDict[str, FrozenOrderedSet[str]]()
        message = f"{domain}: missing reviewed rule ownership"
        raise CannotProbeError(message)
    owners = document.get("owners", FrozenOrderedDict[str, FrozenList[str]]())
    return FrozenOrderedDict.of_pairs(
        (rule, FrozenOrderedSet.of(names)) for rule, names in owners.items()
    )


def linked(text: str) -> bool:
    return any(
        isinstance(rows, list)
        and any(isinstance(row, dict) and "base" in row for row in rows)
        for rows in parsed(text, what="the vector file").values()
    )


def probe_test(
    document: Reviewed | None,
    *,
    domain: str,
    text: str,
) -> str | None:
    probe = document.get("probe") if document is not None else None
    selected = probe.get("test") if probe is not None else None
    if linked(text) and selected is None:
        message = f"{domain}: linked vectors need a reviewed direct-vector test"
        raise CannotProbeError(message)
    return selected


def probed_text(request: RunProbe, *, text: str) -> str:
    match request.candidate:
        case None:
            return text
        case candidate:
            return probe(
                text,
                candidate=candidate,
                keep_rules=request.remove_rules is None,
                remove_rules=request.remove_rules,
            )


def settled(
    asked: Asked,
    *,
    asking: Generator[Asked, bool],
    text: str,
    run: Callable[[str], bool],
) -> Verdicts:
    match asked:
        case RunProbe():
            observed = run(probed_text(asked, text=text))
            return settled(
                asking.send(observed),
                asking=asking,
                text=text,
                run=run,
            )
        case Ok(found):
            return found
        case Err(message):
            raise CannotProbeError(message)
        case _:
            assert_never(asked)


def prove(
    text: str,
    *,
    entries: OrderedSequence[str],
    owners: Owners,
    run: Callable[[str], bool],
) -> Verdicts:
    asking = questions(candidates(text), entries=entries, owners=owners)
    return settled(next(asking), asking=asking, text=text, run=run)


def crate_of(root: Path, *, domain: str) -> str:
    match crates := catching(RepositoryDataError)(repository_data.model_crates)(
        root / DOMAINS
    ):
        case Err():
            raise CannotProbeError(str(crates.error)) from crates.error
        case _:
            return crates.value.get(domain, repository_data.own_crate(domain))


def test_target(
    domain: str,
    *,
    crate: str,
    root: Path,
    package: CargoPackageId,
) -> CargoTarget:
    tests = root / CLEAN_CRATES / crate / "tests"
    own = repository_data.own_crate(domain)
    names = (f"{own}_vectors", *(("vectors",) if own == crate else ()))
    for name in names:
        if is_file(tests / f"{name}.rs") or is_file(tests / name / "main.rs"):
            return CargoTarget(
                package_id=package, name=name, kind="test", test=True
            )
    return CargoTarget(
        package_id=package, name=crate.replace("-", "_"), kind="lib", test=True
    )


def accepted(found: Result[bool, str]) -> bool:
    match found:
        case Ok(passed):
            return passed
        case Err(message):
            raise CannotProbeError(message)
        case _:
            assert_never(found)


def passes(
    executable: Path,
    *,
    cwd: Path,
    selection: str | None,
    vector_file: Path | None = None,
) -> bool:
    chosen = FrozenOrderedDict(
        source=((VECTOR_FILE, str(vector_file)),)
        if vector_file is not None
        else ()
    )
    env = FrozenOrderedDict.of({
        **without_vector_file(FrozenOrderedDict.of(os.environ)),
        **chosen,
    })
    command = test_command(str(executable), selection=selection)
    match found := catching(OSError)(output)(
        *command,
        cwd=cwd,
        env=env,
    ):
        case Err():
            message = "the test runner could not be launched"
            raise CannotProbeError(message) from found.error
        case _:
            result = found.value
            return accepted(
                completed_test(
                    result.stdout,
                    returncode=result.returncode,
                    failure_code=LIBTEST_FAILED,
                    selected=selection,
                ),
            )


def file_runs(
    executable: Path,
    *,
    cwd: Path,
    selection: str | None,
    scratch: Path,
) -> Callable[[str], bool]:
    vector_file = scratch / "vectors.toml"

    def run(text: str) -> bool:
        write_text(vector_file, text)
        return passes(
            executable, cwd=cwd, selection=selection, vector_file=vector_file
        )

    return run


def text_if_file(path: Path) -> str | None:
    return (
        file_task(path.read_text, encoding="utf-8") if is_file(path) else None
    )


def reviewed_text(root: Path, *, name: str) -> str | None:
    return text_if_file(root / OWNERS_FOLDER / f"{name}.toml")


def vector_candidates(text: str, *, path: Path) -> OrderedSequence[Candidate]:
    match found := catching(CannotProbeError)(candidates)(text):
        case Err():
            message = f"{path}: {found.error}"
            raise CannotProbeError(message) from found.error
        case _:
            return found.value


def spec_path(root: Path, *, name: str) -> Path:
    match spec_paths(root).get(name):
        case None:
            message = f"no spec for {name}"
            raise CannotProbeError(message)
        case spec:
            return spec


def load(root: Path, *, name: str) -> Domain:
    spec = read_text(spec_path(root, name=name))
    path = root / VECTORS / f"{name}.toml"
    text = read_text(path)
    found = vector_candidates(text, path=path)
    document = reviewed(reviewed_text(root, name=name), domain=name)
    selected = probe_test(document, domain=name, text=text)
    owners = rule_owners(document, domain=name, required=bool(found))
    return Domain(
        name=name,
        entries=FrozenList.of(parameter_entries(spec)),
        text=text,
        owners=FrozenOrderedDict(source=owners.items()),
        selected=selected,
        candidates=FrozenList.of(found),
        crate=crate_of(root, domain=name),
    )


def owners_checked(found: Domain) -> None:
    match check_owners(
        found.candidates, entries=found.entries, owners=found.owners
    ):
        case Err(message):
            raise CannotProbeError(message)
        case _:
            pass


def verdicts_of(
    root: Path,
    *,
    name: str,
    cwd: Path,
    executable: Path,
    scratch: Path,
) -> FrozenList[tuple[str, Verdict]]:
    loaded = load(root, name=name)
    file_task(scratch.mkdir)
    run = file_runs(
        executable, cwd=cwd, selection=loaded.selected, scratch=scratch
    )
    match found := catching(CannotProbeError)(prove)(
        loaded.text, entries=loaded.entries, owners=loaded.owners, run=run
    ):
        case Err():
            message = f"{loaded.name}: {found.error}"
            raise CannotProbeError(message) from None
        case _:
            return FrozenList.of(found.value.items())


@final
@record
class Planned:
    domain: Domain
    request: BuildRequest


@final
@record
class Prepared:
    domain: Domain
    cwd: Path
    executable: Path


def shown(done: Report) -> int:
    output_text = "\n".join(done.lines)
    _ = sys.stdout.write(f"{output_text}\n")
    return done.unproven


def run_domains(
    prepared: OrderedSequence[Prepared],
    *,
    root: Path,
    scratch: Path,
) -> int:
    with ProcessPoolExecutor() as pool:
        baselines = FrozenList.of(
            (
                item.domain,
                pool.submit(
                    passes, item.executable, cwd=item.cwd, selection=None
                ),
            )
            for item in prepared
        )
        for domain, baseline in baselines:
            if not baseline.result():
                message = f"{domain.name}: the vector test fails on the committed vectors"
                raise CannotProbeError(message)
        for item in prepared:
            owners_checked(item.domain)
        proofs = FrozenList.of(
            (
                item.domain,
                pool.submit(
                    verdicts_of,
                    root,
                    name=item.domain.name,
                    cwd=item.cwd,
                    executable=item.executable,
                    scratch=scratch / str(index),
                ),
            )
            for index, item in enumerate(prepared)
        )
        verdicts = (
            (domain.name, FrozenOrderedDict(source=proof.result()))
            for domain, proof in proofs
        )
        return sum(
            shown(report(name, verdicts=results)) for name, results in verdicts
        )


def package_of(
    packages: OrderedMapping[Path, CargoPackageId],
    *,
    crate_dir: Path,
) -> CargoPackageId:
    match packages.get(crate_dir):
        case str() as package:
            return package
        case _:
            message = f"no workspace package at {crate_dir}"
            raise CannotProbeError(message)


def target_dir() -> Path:
    return Path(
        os.environ.get("CARGO_TARGET_DIR")
        or os.environ.get("CARGO_BUILD_TARGET_DIR")
        or "target"
    )


@catching(OSError, TypeError, ValueError, CalledProcessError)
def planned_builds(
    root: Path,
    *,
    loaded: OrderedSequence[Domain],
    context: BuildContext,
) -> OrderedSequence[Planned]:
    packages = engine_runner.workspace_packages(root)
    return FrozenList.of(
        Planned(
            domain=found,
            request=BuildRequest(
                context=context,
                target=test_target(
                    found.name,
                    crate=found.crate,
                    root=root,
                    package=package_of(
                        packages,
                        crate_dir=root / CLEAN_CRATES / found.crate,
                    ),
                ),
            ),
        )
        for found in loaded
    )


def build_requests(
    root: Path,
    *,
    loaded: OrderedSequence[Domain],
) -> OrderedSequence[Planned]:
    context = BuildContext(
        checkout=root, target_dir=target_dir(), profile="test"
    )
    planned = planned_builds(root, loaded=loaded, context=context)
    match planned:
        case Err():
            raise CannotProbeError(str(planned.error)) from planned.error
        case _:
            pass
    requests = FrozenList.of(plan.request for plan in planned.value)
    for plan in planned.value:
        if requests.count(plan.request) > 1:
            message = (
                f"{plan.domain.name}: its vector test shares the target "
                f"{plan.request.target.name} of {plan.domain.crate} with another domain"
            )
            raise CannotProbeError(message)
    return planned.value


def prepared_of(
    plan: Planned,
    *,
    available: OrderedMapping[BuildRequest, Path],
    root: Path,
) -> Prepared | None:
    match available.get(plan.request):
        case None:
            return None
        case executable:
            return Prepared(
                domain=plan.domain,
                cwd=root / CLEAN_CRATES / plan.domain.crate,
                executable=executable,
            )


def built(
    available: OrderedMapping[BuildRequest, Path],
    *,
    planned: OrderedSequence[Planned],
    root: Path,
) -> FrozenList[Prepared]:
    present = FrozenList.of(
        filter(
            None,
            (
                prepared_of(plan, available=available, root=root)
                for plan in planned
            ),
        )
    )
    if len(present) != len(planned):
        message = "a vector test build is missing"
        raise CannotProbeError(message)
    return present


@catching(CannotProbeError)
def probed_outcome(
    planned: OrderedSequence[Planned],
    *,
    available: OrderedMapping[BuildRequest, Path],
    root: Path,
    scratch: Path,
) -> int:
    return run_domains(
        built(available, planned=planned, root=root),
        root=root,
        scratch=scratch,
    )


@final
class Verification:
    def __init__(
        self,
        planned: OrderedSequence[Planned],
        *,
        root: Path,
    ) -> None:
        self._planned: Final = FrozenList.of(planned)
        self._root: Final = root
        self._found: Result[int, CannotProbeError] = Ok(0)

    def __call__(
        self,
        available: OrderedMapping[BuildRequest, Path],
        scratch: Path,
    ) -> JobResult:
        found = probed_outcome(
            self._planned, available=available, root=self._root, scratch=scratch
        )
        self._found = found
        failed = isinstance(found, Err) or found.value
        return JobResult(outcome="failed" if failed else "passed")

    def unproven(self, *, passed: bool) -> int:
        match found := self._found:
            case Err(error):
                raise error
            case Ok(0) if not passed:
                message = "the vector tests could not complete"
                raise CannotProbeError(message)
            case Ok(count):
                return count
            case _:
                assert_never(found)


def check_domains(root: Path, *, names: OrderedSequence[str]) -> int:
    if not names:
        return 0
    resolved = file_task(root.resolve)
    loaded = FrozenList.of(load(resolved, name=name) for name in names)
    planned = build_requests(resolved, loaded=loaded)
    verification = Verification(planned, root=resolved)
    match receipt := catching(OSError, ValueError, CalledProcessError)(
        run_context.execute
    )(
        "vectors",
        jobs=FrozenList(
            Job(
                name=NAME,
                builds=FrozenList.of(plan.request for plan in planned),
                run=verification,
            )
        ),
        root=resolved,
        environment=FrozenOrderedDict.of(os.environ),
        inputs=FrozenOrderedDict(("domains", ",".join(names))),
    ):
        case Err():
            raise CannotProbeError(str(receipt.error)) from receipt.error
        case _:
            return verification.unproven(passed=receipt.value.passed)


def domains(root: Path) -> FrozenList[str]:
    return FrozenList.of(
        sorted(
            name for name in spec_paths(root) if probed_domain(root, name=name)
        )
    )


def probed_domain(root: Path, *, name: str) -> bool:
    return (
        "." not in name
        and is_file(root / VECTORS / f"{name}.toml")
        and is_directory(root / CLEAN_CRATES / crate_of(root, domain=name))
    )


def check_domain_owners(root: Path, *, name: str) -> None:
    found = load(root, name=name)
    match checked := catching(CannotProbeError)(owners_checked)(found):
        case Err():
            message = f"{name}: {checked.error}"
            raise CannotProbeError(message) from None
        case _:
            _ = sys.stdout.write(f"{owners_line(name)}\n")


def missing_in(root: Path, *, name: str) -> int:
    spec = spec_path(root, name=name)
    path = root / VECTORS / f"{name}.toml"
    text = text_if_file(path) or ""
    found = missing(
        name,
        spec=file_task(spec.read_text, encoding="utf-8"),
        candidates=vector_candidates(text, path=path),
    )
    return shown(found)


def refuse(error: str) -> int:
    _ = sys.stderr.write(f"{NAME}: {error}\n")
    return 2


def checked(root: Path, *, mode: str, named: OrderedSequence[str]) -> int:
    chosen = named or domains(root)
    match mode:
        case "--missing":
            return sum(missing_in(root, name=name) for name in chosen)
        case "--owners":
            for name in chosen:
                check_domain_owners(root, name=name)
            return 0
        case _:
            return check_domains(root, names=chosen)


def run(arguments: OrderedSequence[str], *, root: Path) -> int:
    if FrozenList.of(arguments) in HELP:
        _ = sys.stdout.write(f"{USAGE}\n")
        return 0
    first, *rest = arguments or ("",)
    mode = first if first in {"--missing", "--owners"} else ""
    named = rest if mode else arguments
    match found := catching(CannotProbeError, ValueError)(checked)(
        root, mode=mode, named=FrozenList.of(named)
    ):
        case Err():
            return refuse(str(found.error))
        case _:
            return int(bool(found.value))


def run_vectors(arguments: OrderedSequence[str]) -> int:
    return run(arguments, root=current_directory())


def main() -> int:
    return run(FrozenList.of(sys.argv[1:]), root=current_directory())
