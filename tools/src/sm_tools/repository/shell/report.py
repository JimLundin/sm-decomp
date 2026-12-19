import sys
from io import StringIO
from os import environ
from pathlib import Path
from subprocess import CalledProcessError
from typing import (
    Annotated,
    Final,
    NotRequired,
    TypedDict,
    assert_never,
    final,
    override,
)

from pydantic import Field
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decoded_toml
from std.record import error
from std.result import Err, Ok, catching, raised
from tomli_w import dumps
lazy from std.collections import OrderedSet, ReadableMapping, ReadableSequence
lazy from std.result import Result

from sm_tools.core.engine_runner import build_groups
from sm_tools.repository.core.data import ReplayCaseId
from sm_tools.repository.core.report import (
    MISSING,
    PURPOSE,
    Case,
    CaseView,
    Catalog,
    CodeMap,
    Floor,
    MapPath,
    Options,
    ReplayRuleId,
    Report,
    Rule,
    Target,
    TomlValue,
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
from sm_tools.shell.io import perform_io, temporary_directory
from sm_tools.shell.process import output
from sm_tools.shell.replay_binary import replay_build, verify_package
lazy from sm_tools.core.engine_runner import BuildGroup
lazy from sm_tools.repository.core.report import Role, Source

USAGE: Final = (
    "usage: report map INDEX [--mapping FILE] [--baseline FILE] [--repo ROOT] "
    "[--case ID ...] [--rule RULE] [--path FILE]"
)
HELP: Final = (("-h",), ("--help",))


class StartRow(TypedDict, extra_items=TomlValue):
    source: Source


class CaseRow(TypedDict, extra_items=TomlValue):
    id: ReplayCaseId
    rules: FrozenList[ReplayRuleId]
    start: StartRow


class FloorRow(TypedDict, extra_items=TomlValue):
    id: ReplayCaseId


class CatalogCaseRow(TypedDict, closed=True):
    declaration: CaseRow
    first_compared_cut: NotRequired[int]


class CatalogRow(TypedDict, closed=True):
    index_lock: str
    case: FrozenList[CatalogCaseRow]
    floor: FrozenList[FloorRow]


class TargetRow(TypedDict, closed=True):
    role: Role
    path: MapPath


class RuleRow(TypedDict, closed=True):
    id: ReplayRuleId
    targets: FrozenList[TargetRow]


class CodeMapRow(TypedDict, closed=True):
    version: Annotated[int, Field(ge=0, le=65535, alias="format")]
    rule: FrozenList[RuleRow]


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
        declaration=FrozenOrderedDict[str, TomlValue](
            (
                key,
                FrozenOrderedDict(value.items())
                if isinstance(value, dict)
                else value,
            )
            for key, value in declaration.items()
        ),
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
    return FrozenOrderedDict[str, TomlValue]((
        ("coordinates", view.coordinates),
        ("declaration", view.case.declaration),
        ("reviewed_requirement", view.floor.requirement),
        (
            "declared_relevance",
            FrozenList(
                FrozenOrderedDict[str, TomlValue]((
                    ("id", rule.id),
                    (
                        "targets",
                        FrozenList(
                            FrozenOrderedDict[str, TomlValue]((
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


@catching(OSError, ValueError)
def resolve_path(path: Path) -> Path:
    return perform_io(path.resolve, strict=True)


def resolve_root(root: str) -> Path:
    found = resolve_path(Path(root))
    if isinstance(found, Err):
        raise MapError(message=MISSING) from found.error
    resolved = raised(found)
    if root.endswith(("/", "/.")) and not resolved.is_dir():
        raise MapError(message=MISSING)
    return resolved


@catching(OSError, ValueError)
def contained_file(root: Path, *, path: MapPath) -> bool:
    target = (root / path).resolve(strict=True)
    return target.is_relative_to(root) and target.is_file()


def target_exists(root: Path, *, path: MapPath) -> bool:
    found = contained_file(root, path=path)
    return isinstance(found, Ok) and found.value


def valid_paths(root: Path, *, mapping: CodeMap) -> OrderedSet[MapPath]:
    return FrozenOrderedSet(
        path
        for path in mapped_paths(mapping)
        if relative_target(path) and target_exists(root, path=path)
    )


@catching(OSError, ValueError)
def mapping_text(path: str) -> str:
    return perform_io(Path(path).read_text, encoding="utf-8", newline="")


@catching(ValueError)
def parse_mapping(text: str, *, path: str) -> CodeMap:
    return mapping_of(decoded(decoded_toml(text, CodeMapRow), path))


def read_mapping(path: str) -> CodeMap:
    if path.endswith(("/", "/.")):
        raise MapError(message=MISSING)
    text = mapping_text(path)
    if isinstance(text, Err):
        raise MapError(message=MISSING) from text.error
    mapping = parse_mapping(raised(text), path=path)
    if isinstance(mapping, Err):
        raise MapError(message="Syntax") from mapping.error
    return raised(mapping)


def read_catalog(index: str, *, baseline: str) -> Catalog:
    environment = FrozenOrderedDict(environ.items())
    if configured := environment.get("SM_REPLAY_BIN"):
        return query_catalog(configured, index=index, baseline=baseline)
    with temporary_directory(prefix="replay-catalog-") as directory:
        binary = catalog_binary(Path(directory), environment=environment)
        return query_catalog(binary, index=index, baseline=baseline)


@catching(CargoBuildError)
def pin_catalog(
    scratch: Path, *, group: BuildGroup, environment: ReadableMapping[str, str]
) -> str:
    pinned = build_and_pin(group, environment=environment, scratch=scratch)
    (artifact,) = pinned.values()
    return str(artifact)


def catalog_binary(
    scratch: Path, *, environment: ReadableMapping[str, str]
) -> str:
    package = verify_package(ROOT, environment)
    (group,) = build_groups(
        replay_build(ROOT, package=package, environment=environment)
    )
    found = pin_catalog(scratch, group=group, environment=environment)
    if isinstance(found, Err):
        raise MapError(message=build_failure_text(found.error)) from found.error
    return raised(found)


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


@catching(TypeError, ValueError)
def dump_report(report: Report) -> str:
    return dumps(report_toml(report))


def read_report(query: Options, *, binary: str | None = None) -> Report:
    root = resolve_root(query.repo)
    baseline_path = source_file(
        query.index, named=query.baseline, default="baseline.toml"
    )
    catalog = (
        query_catalog(binary, index=query.index, baseline=baseline_path)
        if binary is not None
        else read_catalog(query.index, baseline=baseline_path)
    )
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
    return map_value(
        map_report(catalog, mapping=mapping, selection=query.selection)
    )


def render(query: Options) -> str:
    rendered = dump_report(read_report(query))
    if isinstance(rendered, Err):
        message = "report: Invalid TOML value"
        raise MapError(message=message) from rendered.error
    return raised(rendered)


def map_value[T](result: Result[T, str]) -> T:
    match result:
        case Ok(value):
            return value
        case Err(reason):
            raise MapError(message=reason)
        case _:
            assert_never(result)


@catching(ValueError, OSError, KeyError, CalledProcessError)
def render_arguments(arguments: ReadableSequence[str]) -> str:
    return render(map_value(options(arguments)))


def main(argv: ReadableSequence[str] | None = None) -> int:
    arguments = (
        FrozenList(argv) if argv is not None else FrozenList(sys.argv[1:])
    )
    if arguments in HELP:
        _ = sys.stdout.write(f"{USAGE}\n")
        return 0
    found = render_arguments(arguments)
    if isinstance(found, Err):
        _ = sys.stderr.write(f"map: {found.error}\n")
        return 1
    _ = sys.stdout.write(raised(found))
    return 0
