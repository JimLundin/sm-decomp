import sys
from io import StringIO
from os import environ
from pathlib import Path
from subprocess import CalledProcessError
from tempfile import TemporaryDirectory
from typing import (
    Annotated,
    Final,
    NotRequired,
    TypedDict,
    assert_never,
    final,
    override,
)
lazy from collections.abc import Mapping, Sequence

from pydantic import Field
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decoded_toml
from std.record import error
from std.result import Err, Ok
from tomli_w import dumps
lazy from std.result import Result

from sm_tools.core.engine_runner import build_groups
from sm_tools.repository.core.report import (
    MISSING,
    PURPOSE,
    Case,
    CaseView,
    Catalog,
    CodeMap,
    Floor,
    Options,
    Report,
    Rule,
    Target,
    invalid_mapping,
    map_report,
    mapped_paths,
    options,
    relative_target,
)
from sm_tools.shell import repository_data
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.decoding import decoded
from sm_tools.shell.engine_runner import (
    CargoBuildError,
    build_and_pin,
    report_build_failure,
)
from sm_tools.shell.process import output
from sm_tools.shell.replay_binary import replay_build, verify_package
lazy from sm_tools.repository.core.report import Role, Source, TomlValue

USAGE: Final = (
    "usage: report map INDEX [--mapping FILE] [--baseline FILE] [--repo ROOT] "
    "[--case ID ...] [--rule RULE] [--path FILE]"
)
HELP: Final = (("-h",), ("--help",))


class StartRow(TypedDict, extra_items=TomlValue):
    source: Source


class CaseRow(TypedDict, extra_items=TomlValue):
    id: str
    rules: Sequence[str]
    start: StartRow


class FloorRow(TypedDict, extra_items=TomlValue):
    id: str


class CatalogCaseRow(TypedDict, closed=True):
    declaration: CaseRow
    first_compared_cut: NotRequired[int]


class CatalogRow(TypedDict, closed=True):
    index_lock: str
    case: Sequence[CatalogCaseRow]
    floor: Sequence[FloorRow]


class TargetRow(TypedDict, closed=True):
    role: Role
    path: str


class RuleRow(TypedDict, closed=True):
    id: str
    targets: Sequence[TargetRow]


class CodeMapRow(TypedDict, closed=True):
    version: Annotated[int, Field(ge=0, le=65535, alias="format")]
    rule: Sequence[RuleRow]


class CaseViewRow(TypedDict, closed=True):
    coordinates: str
    first_compared_cut: NotRequired[int]
    declaration: CaseRow
    reviewed_requirement: FloorRow
    declared_relevance: Sequence[RuleRow]


class ReportRow(TypedDict, closed=True):
    format: Annotated[int, Field(ge=1, le=1)]
    purpose: str
    index_lock: str
    case: Sequence[CaseViewRow]


@final
@error
class MapError(ValueError):
    message: str

    @override
    def __str__(self) -> str:
        return self.message


def catalog_of(row: CatalogRow) -> Catalog:
    return Catalog(
        index_lock=row.get("index_lock"),
        cases=FrozenList(map(catalog_case, row.get("case"))),
        floors=FrozenList(
            Floor(
                id=floor.get("id"), requirement=FrozenOrderedDict(floor.items())
            )
            for floor in row.get("floor")
        ),
    )


def catalog_case(row: CatalogCaseRow) -> Case:
    declaration = row.get("declaration")
    start = declaration.get("start")
    return Case(
        id=declaration.get("id"),
        rules=declaration.get("rules"),
        source=start.get("source"),
        declaration=FrozenOrderedDict(declaration.items()),
        first_compared_cut=row.get("first_compared_cut"),
    )


def mapping_of(row: CodeMapRow) -> CodeMap:
    return CodeMap(
        version=row.get("version"),
        rules=FrozenList(
            Rule(
                id=rule.get("id"),
                targets=FrozenList(
                    Target(role=target.get("role"), path=target.get("path"))
                    for target in rule.get("targets")
                ),
            )
            for rule in row.get("rule")
        ),
    )


def case_toml(view: CaseView) -> FrozenOrderedDict[str, TomlValue]:
    cut = view.case.first_compared_cut
    return FrozenOrderedDict((
        ("coordinates", view.coordinates),
        ("declaration", view.case.declaration),
        ("reviewed_requirement", view.floor.requirement),
        (
            "declared_relevance",
            FrozenList(
                FrozenOrderedDict((
                    ("id", rule.id),
                    (
                        "targets",
                        FrozenList(
                            FrozenOrderedDict((
                                ("role", target.role),
                                ("path", target.path),
                            ))
                            for target in rule.targets
                        ),
                    ),
                ))
                for rule in view.relevance
            ),
        ),
        *((("first_compared_cut", cut),) if cut is not None else ()),
    ))


def report_toml(report: Report) -> FrozenOrderedDict[str, TomlValue]:
    return FrozenOrderedDict((
        ("format", 1),
        ("purpose", PURPOSE),
        ("index_lock", report.index_lock),
        ("case", FrozenList(map(case_toml, report.cases))),
    ))


def resolve_root(root: str) -> Path:
    try:
        resolved = Path(root).resolve(strict=True)
    except (OSError, ValueError) as error:
        raise MapError(message=MISSING) from error
    if root.endswith(("/", "/.")) and not resolved.is_dir():
        raise MapError(message=MISSING)
    return resolved


def target_exists(root: Path, *, path: str) -> bool:
    try:
        target = (root / path).resolve(strict=True)
        return target.is_relative_to(root) and target.is_file()
    except OSError, ValueError:
        return False


def valid_paths(root: Path, *, mapping: CodeMap) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        path
        for path in mapped_paths(mapping)
        if relative_target(path) and target_exists(root, path=path)
    )


def read_mapping(path: str) -> CodeMap:
    if path.endswith(("/", "/.")):
        raise MapError(message=MISSING)
    try:
        text = Path(path).read_text(encoding="utf-8", newline="")
    except (OSError, ValueError) as error:
        raise MapError(message=MISSING) from error
    try:
        return mapping_of(decoded(decoded_toml(text, schema=CodeMapRow), path))
    except ValueError as error:
        message = "Syntax"
        raise MapError(message=message) from error


def read_catalog(index: str, *, baseline: str) -> Catalog:
    environment = FrozenOrderedDict(environ.items())
    if configured := environment.get("SM_REPLAY_BIN"):
        return query_catalog(configured, index=index, baseline=baseline)
    with TemporaryDirectory(prefix="replay-catalog-") as directory:
        binary = catalog_binary(Path(directory), environment=environment)
        return query_catalog(binary, index=index, baseline=baseline)


def catalog_binary(scratch: Path, *, environment: Mapping[str, str]) -> str:
    package = verify_package(ROOT, environment)
    (group,) = build_groups(
        replay_build(ROOT, package=package, environment=environment)
    )
    try:
        pinned = build_and_pin(group, environment=environment, scratch=scratch)
        (artifact,) = pinned.values()
    except CargoBuildError as error:
        raise MapError(message=build_failure_text(error)) from error
    return str(artifact)


def build_failure_text(error: CargoBuildError) -> str:
    messages = StringIO()

    def append(message: str) -> None:
        _ = messages.write(f"\n{message}")

    _ = messages.write(str(error))
    report_build_failure(error, log=append)
    return messages.getvalue()


def query_catalog(binary: str, *, index: str, baseline: str) -> Catalog:
    command = (binary, "catalog", index, baseline)
    result = output(*command)
    if result.returncode:
        detail = result.stderr.decode(errors="replace").rstrip()
        raise MapError(
            message=detail.removeprefix("replay: ")
            or f"replay catalog exited {result.returncode}"
        )
    return catalog_of(
        repository_data.decoded(
            "replay catalog", data=result.stdout, schema=CatalogRow
        )
    )


def source_file(index: str, *, named: str | None, default: str) -> str:
    return named if named is not None else str(Path(index).parent / default)


def render(query: Options) -> str:
    root = resolve_root(query.repo)
    baseline_path = source_file(
        query.index, named=query.baseline, default="baseline.toml"
    )
    catalog = read_catalog(query.index, baseline=baseline_path)
    mapping_path = source_file(
        query.index, named=query.mapping, default="code-map.toml"
    )
    mapping = read_mapping(mapping_path)
    reason = invalid_mapping(
        mapping,
        cases=catalog.cases,
        valid_paths=valid_paths(root, mapping=mapping),
    )
    if reason is not None:
        raise MapError(message=reason)
    report = map_report(catalog, mapping=mapping, selection=query.selection)
    rendered = map_value(report)
    try:
        return dumps(report_toml(rendered))
    except (TypeError, ValueError) as error:
        message = "report: Invalid TOML value"
        raise MapError(message=message) from error


def map_value[T](result: Result[T, str]) -> T:
    match result:
        case Ok(value):
            return value
        case Err(reason):
            raise MapError(message=reason)
        case _:
            assert_never(result)


def main(argv: Sequence[str] | None = None) -> int:
    arguments = (
        FrozenList(argv) if argv is not None else FrozenList(sys.argv[1:])
    )
    if arguments in HELP:
        _ = sys.stdout.write(f"{USAGE}\n")
        return 0
    try:
        text = render(map_value(options(arguments)))
    except (ValueError, OSError, KeyError, CalledProcessError) as error:
        _ = sys.stderr.write(f"map: {error}\n")
        return 1
    _ = sys.stdout.write(text)
    return 0
