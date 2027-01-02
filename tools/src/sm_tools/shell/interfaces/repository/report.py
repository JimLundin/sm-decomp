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

from std.codec import Toml
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import error
from std.result import Err, Ok, catching, raised
from std.schema import Range, keyed
from tomli_w import dumps
lazy from std.collections import OrderedMapping, OrderedSequence, OrderedSet
lazy from std.result import Result

from sm_tools.core.engine_runner import build_groups
from sm_tools.core.repository.data import ReplayCaseId
from sm_tools.core.repository.report import (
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
from sm_tools.shell.application import repository_data
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.engine_runner import (
    CargoBuildError,
    build_and_pin,
    report_build_failure,
)
from sm_tools.shell.application.io import (
    file_task,
    is_directory,
    is_file,
    resolved,
    temporary_directory,
)
from sm_tools.shell.application.process import output
from sm_tools.shell.application.replay_binary import (
    replay_build,
    verify_package,
)
lazy from sm_tools.core.engine_runner import BuildGroup
lazy from sm_tools.core.repository.report import Role, Source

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


@keyed(FrozenOrderedDict.of({"version": "format"}))
class CodeMapRow(TypedDict, closed=True):
    version: Annotated[int, Range(least=0, most=65535)]
    rule: FrozenList[RuleRow]


@final
@error
class MapError(ValueError):
    message: str

    @override
    def __str__(self) -> str:
        return self.message


def catalog_of(row: CatalogRow) -> Catalog:
    entries = row.get("case")
    return Catalog(
        index_lock=row.get("index_lock"),
        cases=FrozenList.of(map(catalog_case, entries)),
        floors=FrozenList.of(
            Floor(
                id=floor.get("id"),
                requirement=FrozenOrderedDict(source=floor.items()),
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
        declaration=FrozenOrderedDict[str, TomlValue].of_pairs(
            (
                key,
                FrozenOrderedDict(source=value.items())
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
        rules=FrozenList.of(
            Rule(
                id=rule.get("id"),
                targets=FrozenList.of(
                    Target(role=target.get("role"), path=target.get("path"))
                    for target in rule.get("targets")
                ),
            )
            for rule in row.get("rule")
        ),
    )


def case_toml(view: CaseView) -> FrozenOrderedDict[str, TomlValue]:
    cut = view.case.first_compared_cut
    return FrozenOrderedDict[str, TomlValue](
        ("coordinates", view.coordinates),
        ("declaration", view.case.declaration),
        ("reviewed_requirement", view.floor.requirement),
        (
            "declared_relevance",
            FrozenList.of(
                FrozenOrderedDict[str, TomlValue](
                    ("id", rule.id),
                    (
                        "targets",
                        FrozenList.of(
                            FrozenOrderedDict[str, TomlValue](
                                ("role", target.role),
                                ("path", target.path),
                            )
                            for target in rule.targets
                        ),
                    ),
                )
                for rule in view.relevance
            ),
        ),
        *((("first_compared_cut", cut),) if cut is not None else ()),
    )


def report_toml(report: Report) -> FrozenOrderedDict[str, TomlValue]:
    return FrozenOrderedDict(
        ("format", 1),
        ("purpose", PURPOSE),
        ("index_lock", report.index_lock),
        ("case", FrozenList.of(map(case_toml, report.cases))),
    )


@catching(OSError, ValueError)
def resolve_path(path: Path) -> Path:
    return resolved(path, strict=True)


def resolve_root(root: str) -> Path:
    found = resolve_path(Path(root))
    match found:
        case Err():
            raise MapError(message=MISSING) from found.error
        case _:
            pass
    resolved = raised(found)
    if root.endswith(("/", "/.")) and not is_directory(resolved):
        raise MapError(message=MISSING)
    return resolved


@catching(OSError, ValueError)
def contained_file(root: Path, *, path: MapPath) -> bool:
    target = resolved(root / path, strict=True)
    return target.is_relative_to(root) and is_file(target)


def target_exists(root: Path, *, path: MapPath) -> bool:
    found = contained_file(root, path=path)
    return isinstance(found, Ok) and found.value


def valid_paths(root: Path, *, mapping: CodeMap) -> OrderedSet[MapPath]:
    return FrozenOrderedSet.of(
        path
        for path in mapped_paths(mapping)
        if relative_target(path) and target_exists(root, path=path)
    )


@catching(OSError, ValueError)
def mapping_text(path: Path) -> str:
    return file_task(path.read_text, encoding="utf-8", newline="")


@catching(ValueError)
def parse_mapping(text: str, *, origin: str) -> CodeMap:
    row = decoded(Toml(CodeMapRow).parse(text), origin)
    return mapping_of(row)


def read_mapping(path_text: str) -> CodeMap:
    if path_text.endswith(("/", "/.")):
        raise MapError(message=MISSING)
    text = mapping_text(Path(path_text))
    match text:
        case Err():
            raise MapError(message=MISSING) from text.error
        case _:
            pass
    match mapping := parse_mapping(raised(text), origin=path_text):
        case Err():
            raise MapError(message="Syntax") from mapping.error
        case _:
            return raised(mapping)


def read_catalog(index: str, *, baseline: str) -> Catalog:
    environment = FrozenOrderedDict(source=environ.items())
    if configured := environment.get("SM_REPLAY_BIN"):
        return query_catalog(configured, index=index, baseline=baseline)
    with temporary_directory(prefix="replay-catalog-") as directory:
        binary = catalog_binary(Path(directory), environment=environment)
        return query_catalog(binary, index=index, baseline=baseline)


@catching(CargoBuildError)
def pin_catalog(
    scratch: Path,
    *,
    group: BuildGroup,
    environment: OrderedMapping[str, str],
) -> str:
    pinned = build_and_pin(group, environment=environment, scratch=scratch)
    [artifact] = pinned.values()
    return str(artifact)


def catalog_binary(
    scratch: Path,
    *,
    environment: OrderedMapping[str, str],
) -> str:
    package = verify_package(ROOT, environment)
    [group] = build_groups(
        replay_build(ROOT, package=package, environment=environment)
    )
    match found := pin_catalog(scratch, group=group, environment=environment):
        case Err():
            raise MapError(
                message=build_failure_text(found.error)
            ) from found.error
        case _:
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
    match rendered := dump_report(read_report(query)):
        case Err():
            message = "report: Invalid TOML value"
            raise MapError(message=message) from rendered.error
        case _:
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
def render_arguments(arguments: OrderedSequence[str]) -> str:
    request = options(arguments)
    return render(map_value(request))


def main(argv: OrderedSequence[str] | None = None) -> int:
    arguments = (
        FrozenList.of(argv) if argv is not None else FrozenList.of(sys.argv[1:])
    )
    if arguments in HELP:
        _ = sys.stdout.write(f"{USAGE}\n")
        return 0
    match found := render_arguments(arguments):
        case Err():
            _ = sys.stderr.write(f"map: {found.error}\n")
            return 1
        case _:
            _ = sys.stdout.write(raised(found))
            return 0
