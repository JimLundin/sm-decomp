import os
import re
import sys
from concurrent.futures import ProcessPoolExecutor
from datetime import date, datetime, time
from functools import lru_cache
from itertools import accumulate, islice
from json import dumps
from pathlib import Path
from tomllib import TOMLDecodeError, loads
from typing import (
    Annotated,
    Final,
    NotRequired,
    TypedDict,
    assert_never,
    cast,
    final,
)
lazy from collections.abc import (
    Callable,
    Generator,
    Iterator,
    Mapping,
    Sequence,
)

import msgspec
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSet,
)
from std.record import record
from std.result import Err, Ok, Result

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
    Asked,
    Candidate,
    CannotProbeError,
    Domain,
    Owners,
    Report,
    RunProbe,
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
from sm_tools.core.engine_runner import BuildContext, BuildRequest, CargoTarget
from sm_tools.shell import engine_runner, process, repository_data, run_context
from sm_tools.shell.engine_runner import Job, JobResult

RULES_TABLE: Final = "[vector.rules]"
VECTOR_TABLE: Final = "[[vector]]"
INLINE_RULES: Final = re.compile(r"rules\s*=")
VECTOR_ID: Final = re.compile(r'^(id\s*=\s*)"[^"]*"')
SELECTION: Final = r"\A[A-Za-z_][A-Za-z_0-9]*(?:::[A-Za-z_][A-Za-z_0-9]*)*\Z"

type TomlValue = (
    str
    | bool
    | int
    | float
    | datetime
    | date
    | time
    | TomlTable
    | Sequence[TomlValue]
)
type TomlTable = Mapping[str, TomlValue]


@lru_cache(maxsize=2)
def parsed(text: str, *, what: str) -> TomlTable:
    try:
        return cast("TomlTable", loads(text))
    except TOMLDecodeError as error:
        message = f"{what} is not TOML: {error}"
        raise CannotProbeError(message) from None


class VectorRow(TypedDict, total=False, extra_items=object):
    id: str
    entries: Sequence[str]
    rules: Mapping[str, object]


class VectorDocument(TypedDict, extra_items=object):
    vector: NotRequired[Sequence[VectorRow]]


def vectors(text: str) -> FrozenList[TomlTable]:
    rows = parsed(text, what="the vector file").get("vector", ())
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
            parsed(text, what="the vector file"),
            type=VectorDocument,
            strict=True,
        )
    except msgspec.ValidationError as error:
        message = f"the vector file: {error}"
        raise CannotProbeError(message) from error
    return FrozenList(
        Candidate(
            index=index,
            id=row.get("id", ""),
            entries=FrozenOrderedSet(row.get("entries", ())),
            rules=FrozenOrderedSet(
                row.get("rules", FrozenOrderedDict[str, object]())
            ),
        )
        for index, row in enumerate(document.get("vector", ()))
        if row.get("rules")
    )


def block_bounds(text: str, *, index: int) -> tuple[int, int]:
    lines = text.splitlines()
    starts = FrozenList(
        n for n, line in enumerate(lines) if line.startswith(VECTOR_TABLE)
    )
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


def with_table(seen: tuple[str, str], line: str) -> tuple[str, str]:
    _, table = seen
    return line, line.strip() if line.startswith("[") else table


def tabled(lines: Sequence[str]) -> Iterator[tuple[str, str]]:
    return islice(accumulate(lines, with_table, initial=("", "")), 1, None)


def without_rules(lines: Sequence[str]) -> FrozenList[str]:
    return FrozenList(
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
        case Mapping():
            members = ", ".join(
                dumps(key) + " = " + inline_toml(item)
                for key, item in value.items()
            )
            return "{ " + members + " }"
        case Sequence():
            return "[" + ", ".join(inline_toml(item) for item in value) + "]"
        case _:
            message = "unsupported rule value"
            raise CannotProbeError(message)


def renamed(lines: Sequence[str], *, probe_id: str) -> FrozenList[str]:
    return FrozenList(
        VECTOR_ID.sub(lambda m: f'{m.group(1)}"{probe_id}"', line)
        if table == VECTOR_TABLE
        else line
        for line, table in tabled(lines)
    )


def rules_of(row: TomlTable) -> TomlTable:
    try:
        return cast(
            "TomlTable",
            msgspec.convert(
                row.get("rules", FrozenOrderedDict()),
                type=dict[str, object],
                strict=True,
            ),
        )
    except msgspec.ValidationError as error:
        message = f"the vector file: {error}"
        raise CannotProbeError(message) from error


def remaining_rules(
    candidate: Candidate, *, row: TomlTable, removed: OrderedSet[str] | None
) -> TomlTable:
    rules = rules_of(row)
    dropped = removed if removed is not None else FrozenOrderedSet(rules)
    unknown = next((rule for rule in dropped if rule not in rules), None)
    if unknown is not None:
        message = f"{candidate.id}: unknown override {unknown}"
        raise CannotProbeError(message)
    return FrozenOrderedDict(
        (key, value) for key, value in rules.items() if key not in dropped
    )


def probed_row(
    rows: Sequence[TomlTable], *, candidate: Candidate, probe_id: str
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


def with_rules(lines: Sequence[str], *, rules: TomlTable) -> FrozenList[str]:
    if not rules:
        return FrozenList(lines)
    head, *tail = lines
    return FrozenList((head, f"rules = {inline_toml(rules)}", *tail))


def expected_row(
    row: TomlTable, *, probe_id: str, rules: TomlTable, keep_rules: bool
) -> TomlTable:
    renamed_row = FrozenOrderedDict({**row, "id": probe_id})
    if keep_rules:
        return renamed_row
    kept = FrozenOrderedDict(
        (key, value) for key, value in renamed_row.items() if key != "rules"
    )
    return FrozenOrderedDict({**kept, "rules": rules}) if rules else kept


def same_but_rows(
    loaded: TomlTable, *, original: TomlTable, rows: Sequence[TomlTable]
) -> bool:
    found = loaded.get("vector")
    return (
        FrozenOrderedDict(loaded)
        == FrozenOrderedDict({**original, "vector": found})
        and isinstance(found, list)
        and FrozenList(cast("list[TomlTable]", found)) == FrozenList(rows)
    )


@lru_cache(maxsize=256)
def probe(
    text: str,
    *,
    candidate: Candidate,
    keep_rules: bool,
    remove_rules: OrderedSet[str] | None = None,
) -> str:
    original = parsed(text, what="the vector file")
    rows = vectors(text)
    probe_id = candidate.id + PROBE_SUFFIX
    row = probed_row(rows, candidate=candidate, probe_id=probe_id)
    start, end = block_bounds(text, index=candidate.index)
    every_line = text.splitlines()
    block = FrozenList(every_line[start:end])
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
    expected_rows = FrozenList((
        *rows[:index],
        expected_row(
            row, probe_id=probe_id, rules=rules, keep_rules=keep_rules
        ),
        *rows[index + 1 :],
    ))
    if not same_but_rows(
        cast("TomlTable", loads(probed)), original=original, rows=expected_rows
    ):
        message = (
            f"{candidate.id}: replacement changes the case or unrelated content"
        )
        raise CannotProbeError(message)
    return probed


class ProbeSelection(TypedDict, closed=True):
    test: Annotated[str, msgspec.Meta(pattern=SELECTION)]


class Reviewed(TypedDict, closed=True):
    owners: Mapping[str, Sequence[str]]
    probe: NotRequired[ProbeSelection]


def reviewed(text: str | None, *, domain: str) -> Reviewed | None:
    if text is None:
        return None
    try:
        return msgspec.convert(
            parsed(text, what=f"{domain}: {domain}.toml"),
            type=Reviewed,
            strict=True,
        )
    except msgspec.ValidationError as error:
        message = f"{domain}.toml: {error}"
        raise CannotProbeError(message) from error


def rule_owners(
    document: Reviewed | None, *, domain: str, required: bool
) -> Owners:
    if document is None:
        if not required:
            return FrozenOrderedDict()
        message = f"{domain}: missing reviewed rule ownership"
        raise CannotProbeError(message)
    return FrozenOrderedDict(
        (rule, FrozenOrderedSet(names))
        for rule, names in document.get("owners", FrozenOrderedDict()).items()
    )


def linked(text: str) -> bool:
    return any(
        isinstance(rows, list)
        and any(isinstance(row, dict) and "base" in row for row in rows)
        for rows in parsed(text, what="the vector file").values()
    )


def probe_test(
    document: Reviewed | None, *, domain: str, text: str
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
            return settled(
                asking.send(run(probed_text(asked, text=text))),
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
    entries: Sequence[str],
    owners: Owners,
    run: Callable[[str], bool],
) -> Verdicts:
    asking = questions(candidates(text), entries=entries, owners=owners)
    return settled(next(asking), asking=asking, text=text, run=run)


def crate_of(root: Path, *, domain: str) -> str:
    try:
        crates = repository_data.model_crates(root / DOMAINS)
    except repository_data.RepositoryDataError as error:
        raise CannotProbeError(str(error)) from error
    return crates.get(domain, repository_data.own_crate(domain))


def test_target(
    domain: str, *, crate: str, root: Path, package: str
) -> CargoTarget:
    tests = root / CLEAN_CRATES / crate / "tests"
    own = repository_data.own_crate(domain)
    names = (f"{own}_vectors", *(("vectors",) if own == crate else ()))
    for name in names:
        if (tests / f"{name}.rs").is_file() or (
            tests / name / "main.rs"
        ).is_file():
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
        ((VECTOR_FILE, str(vector_file)),) if vector_file is not None else ()
    )
    env = FrozenOrderedDict({**without_vector_file(os.environ), **chosen})
    try:
        result = process.run(
            test_command(str(executable), selection=selection),
            cwd=cwd,
            environment=env,
        )
    except OSError as error:
        message = "the test runner could not be launched"
        raise CannotProbeError(message) from error
    return accepted(
        completed_test(
            result.stdout,
            returncode=result.status,
            failure_code=LIBTEST_FAILED,
            selected=selection,
        )
    )


def file_runs(
    executable: Path, *, cwd: Path, selection: str | None, scratch: Path
) -> Callable[[str], bool]:
    vector_file = scratch / "vectors.toml"

    def run(text: str) -> bool:
        _ = vector_file.write_text(text, encoding="utf-8")
        return passes(
            executable, cwd=cwd, selection=selection, vector_file=vector_file
        )

    return run


def text_if_file(path: Path) -> str | None:
    return path.read_text(encoding="utf-8") if path.is_file() else None


def reviewed_text(root: Path, *, name: str) -> str | None:
    return text_if_file(root / OWNERS_FOLDER / f"{name}.toml")


def vector_candidates(text: str, *, path: Path) -> FrozenList[Candidate]:
    try:
        return candidates(text)
    except CannotProbeError as error:
        message = f"{path}: {error}"
        raise CannotProbeError(message) from error


def load(root: Path, *, name: str) -> Domain:
    spec = (root / SPECS / f"{name}.md").read_text(encoding="utf-8")
    path = root / VECTORS / f"{name}.toml"
    text = path.read_text(encoding="utf-8")
    found = vector_candidates(text, path=path)
    document = reviewed(reviewed_text(root, name=name), domain=name)
    selected = probe_test(document, domain=name, text=text)
    owners = rule_owners(document, domain=name, required=bool(found))
    return Domain(
        name=name,
        entries=parameter_entries(spec),
        text=text,
        owners=owners,
        selected=selected,
        candidates=found,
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
    root: Path, *, name: str, cwd: Path, executable: Path, scratch: Path
) -> FrozenList[tuple[str, Verdict]]:
    loaded = load(root, name=name)
    scratch.mkdir()
    run = file_runs(
        executable, cwd=cwd, selection=loaded.selected, scratch=scratch
    )
    try:
        found = prove(
            loaded.text, entries=loaded.entries, owners=loaded.owners, run=run
        )
    except CannotProbeError as error:
        message = f"{loaded.name}: {error}"
        raise CannotProbeError(message) from None
    return FrozenList(found.items())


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
    print("\n".join(done.lines))
    return done.unproven


def run_domains(
    prepared: Sequence[Prepared], *, root: Path, scratch: Path
) -> int:
    with ProcessPoolExecutor() as pool:
        baselines = FrozenList(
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
        proofs = FrozenList(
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
        return sum(
            shown(
                report(domain.name, verdicts=FrozenOrderedDict(proof.result()))
            )
            for domain, proof in proofs
        )


def package_of(packages: Mapping[Path, str], *, crate_dir: Path) -> str:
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


def build_requests(
    root: Path, *, loaded: Sequence[Domain]
) -> FrozenList[Planned]:
    context = BuildContext(
        checkout=root, target_dir=target_dir(), profile="test"
    )
    try:
        packages = engine_runner.workspace_packages(root)
        planned = FrozenList(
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
    except (OSError, TypeError, ValueError, process.CommandError) as error:
        raise CannotProbeError(str(error)) from error
    requests = FrozenList(plan.request for plan in planned)
    for plan in planned:
        if requests.count(plan.request) > 1:
            message = (
                f"{plan.domain.name}: its vector test shares the target "
                f"{plan.request.target.name} of {plan.domain.crate} with another domain"
            )
            raise CannotProbeError(message)
    return planned


def prepared_of(
    plan: Planned, *, available: Mapping[BuildRequest, Path], root: Path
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
    available: Mapping[BuildRequest, Path],
    *,
    planned: Sequence[Planned],
    root: Path,
) -> FrozenList[Prepared]:
    present = FrozenList(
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


def probed_outcome(
    planned: Sequence[Planned],
    *,
    available: Mapping[BuildRequest, Path],
    root: Path,
    scratch: Path,
) -> int | CannotProbeError:
    try:
        return run_domains(
            built(available, planned=planned, root=root),
            root=root,
            scratch=scratch,
        )
    except CannotProbeError as error:
        return error


@final
class Verification:
    def __init__(self, planned: Sequence[Planned], *, root: Path) -> None:
        self._planned: Final = FrozenList(planned)
        self._root: Final = root
        self._found: int | CannotProbeError = 0

    def __call__(
        self, available: Mapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        found = probed_outcome(
            self._planned, available=available, root=self._root, scratch=scratch
        )
        self._found = found
        failed = isinstance(found, CannotProbeError) or found
        return JobResult(outcome="failed" if failed else "passed")

    def unproven(self, *, passed: bool) -> int:
        match self._found:
            case CannotProbeError() as error:
                raise error
            case 0 if not passed:
                message = "the vector tests could not complete"
                raise CannotProbeError(message)
            case found:
                return found


def check_domains(root: Path, *, names: Sequence[str]) -> int:
    if not names:
        return 0
    resolved = root.resolve()
    loaded = FrozenList(load(resolved, name=name) for name in names)
    planned = build_requests(resolved, loaded=loaded)
    verification = Verification(planned, root=resolved)
    try:
        receipt = run_context.execute(
            "vectors",
            FrozenList((
                Job(
                    name=NAME,
                    builds=FrozenList(plan.request for plan in planned),
                    run=verification,
                ),
            )),
            root=resolved,
            environment=os.environ,
            inputs=FrozenOrderedDict((("domains", ",".join(names)),)),
        )
    except (OSError, ValueError, process.CommandError) as error:
        raise CannotProbeError(str(error)) from error
    return verification.unproven(passed=receipt.passed)


def domains(root: Path) -> FrozenList[str]:
    return FrozenList(
        sorted(
            spec.stem
            for spec in (root / SPECS).glob("*.md")
            if probed_domain(root, name=spec.stem)
        )
    )


def probed_domain(root: Path, *, name: str) -> bool:
    return (
        "." not in name
        and (root / VECTORS / f"{name}.toml").is_file()
        and (root / CLEAN_CRATES / crate_of(root, domain=name)).is_dir()
    )


def check_domain_owners(root: Path, *, name: str) -> None:
    found = load(root, name=name)
    try:
        owners_checked(found)
    except CannotProbeError as error:
        message = f"{name}: {error}"
        raise CannotProbeError(message) from None
    print(owners_line(name))


def missing_in(root: Path, *, name: str) -> int:
    spec = root / SPECS / f"{name}.md"
    if not spec.is_file():
        message = f"no spec {spec}"
        raise CannotProbeError(message)
    path = root / VECTORS / f"{name}.toml"
    text = text_if_file(path) or ""
    found = missing(
        name,
        spec=spec.read_text(encoding="utf-8"),
        candidates=vector_candidates(text, path=path),
    )
    print("\n".join(found.lines))
    return found.unproven


def refuse(error: str) -> int:
    print(f"{NAME}: {error}", file=sys.stderr)
    return 2


def checked(root: Path, *, mode: str, named: Sequence[str]) -> int:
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


def run(arguments: Sequence[str], *, root: Path) -> int:
    if FrozenList(arguments) in HELP:
        print(USAGE)
        return 0
    first, *rest = arguments or ("",)
    mode = first if first in {"--missing", "--owners"} else ""
    named = rest if mode else arguments
    try:
        return 1 if checked(root, mode=mode, named=named) else 0
    except CannotProbeError as error:
        return refuse(str(error))


def run_vectors(arguments: Sequence[str]) -> int:
    return run(arguments, root=Path.cwd())


def main() -> int:
    return run(FrozenList(sys.argv[1:]), root=Path.cwd())
