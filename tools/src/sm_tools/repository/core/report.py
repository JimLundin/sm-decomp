from dataclasses import dataclass
from typing import Annotated, Literal, NotRequired, TypedDict, assert_never
lazy from collections.abc import Mapping, Sequence

from pydantic import Field
from std.collections import FrozenOrderedDict, FrozenOrderedSet
from std.schema import Range

type TomlValue = (
    str | int | bool | Sequence[TomlValue] | Mapping[str, TomlValue]
)
type Source = Literal[
    "cache-cut",
    "played-continuation",
    "native-opportunity",
    "native-seed",
    "native-record",
    "native-sender-offer",
    "constructed-sender-offer",
]


class Start(TypedDict, extra_items=TomlValue):
    source: Source


class Case(TypedDict, extra_items=TomlValue):
    id: str
    rules: Sequence[str]
    start: Start


class Floor(TypedDict, extra_items=TomlValue):
    id: str


class CatalogCase(TypedDict, closed=True):
    declaration: Case
    first_compared_cut: NotRequired[int]


class Catalog(TypedDict, closed=True):
    index_lock: str
    case: Sequence[CatalogCase]
    floor: Sequence[Floor]


type Role = Literal["model", "adapter", "navigation"]


class Target(TypedDict, closed=True):
    role: Role
    path: str


class Rule(TypedDict, closed=True):
    id: str
    targets: Sequence[Target]


class CodeMap(TypedDict, closed=True):
    version: Annotated[int, Range(least=0, most=65535), Field(alias="format")]
    rule: Sequence[Rule]


class CaseView(TypedDict, closed=True):
    coordinates: str
    first_compared_cut: NotRequired[int]
    declaration: Case
    reviewed_requirement: Floor
    declared_relevance: Sequence[Rule]


class Report(TypedDict, closed=True):
    format: Literal[1]
    purpose: str
    index_lock: str
    case: Sequence[CaseView]


class MapError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


@dataclass(frozen=True, slots=True)
class Selection:
    ids: Sequence[str]
    rule: str | None
    path: str | None


@dataclass(frozen=True, slots=True)
class Options:
    index: str
    mapping: str | None
    baseline: str | None
    repo: str
    selection: Selection


PURPOSE = (
    "Declared navigation and reviewed requirements; no replay executed; "
    "no exhaustive impact or dynamic coverage claim; complete index remains required for landing"
)

FLAGS = ("--mapping", "--baseline", "--repo", "--rule", "--path")
ARGUMENTS = "Arguments"
MISSING = "Missing"
UNSAFE_COMPONENTS = ("", ".", "..")


def options(arguments: Sequence[str]) -> Options:
    match arguments:
        case ["map", index, *rest] if index.rstrip("/") and len(rest) % 2 == 0:
            pass
        case _:
            raise MapError(ARGUMENTS)

    return flags_for_index(index, rest)


def flags_for_index(index: str, rest: Sequence[str]) -> Options:
    flags: dict[str, str] = {}
    ids: list[str] = []
    values = iter(rest)
    for flag, value in zip(values, values, strict=True):
        if flag == "--case":
            ids.append(value)
            continue
        if flag not in FLAGS or flag in flags:
            raise MapError(ARGUMENTS)
        flags.update({flag: value})
    repo = flags.get("--repo", ".")
    if not repo:
        raise MapError(MISSING)
    return Options(
        index,
        flags.get("--mapping"),
        flags.get("--baseline"),
        repo,
        Selection(tuple(ids), flags.get("--rule"), flags.get("--path")),
    )


def relative_target(path: str) -> bool:
    return all(part not in UNSAFE_COMPONENTS for part in path.split("/"))


def mapped_paths(mapping: CodeMap) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        target.get("path")
        for rule in mapping.get("rule")
        for target in rule.get("targets")
    )


def validate_targets(rule: Rule, valid_paths: FrozenOrderedSet[str]) -> None:
    targets = rule.get("targets")
    paths = set[str]()
    for target in targets:
        path = target.get("path")
        if path not in valid_paths:
            message = f"InvalidTarget({path!r})"
            raise MapError(message)
        if path in paths:
            message = f"DuplicateTarget({path!r})"
            raise MapError(message)
        paths.add(path)
    roles = FrozenOrderedSet(target.get("role") for target in targets)
    if "model" not in roles or "adapter" not in roles:
        message = f"MissingRole({rule.get('id')!r})"
        raise MapError(message)


def declarations(cases: Sequence[CatalogCase]) -> Sequence[Case]:
    return tuple(row.get("declaration") for row in cases)


def validate_mapping(
    mapping: CodeMap,
    cases: Sequence[CatalogCase],
    valid_paths: FrozenOrderedSet[str],
) -> None:
    if mapping.get("version") != 1:
        message = "Format"
        raise MapError(message)
    inventory = FrozenOrderedSet(
        rule for case in declarations(cases) for rule in case.get("rules")
    )
    mapped = set[str]()
    for rule in mapping.get("rule"):
        identity = rule.get("id")
        if identity in mapped:
            message = f"DuplicateRule({identity!r})"
            raise MapError(message)
        if identity not in inventory:
            message = f"UnknownRule({identity!r})"
            raise MapError(message)
        mapped.add(identity)
        validate_targets(rule, valid_paths)
    missing = min(
        (identity for identity in inventory if identity not in mapped),
        default=None,
    )
    if missing is not None:
        message = f"MissingRule({missing!r})"
        raise MapError(message)


def validate_case_ids(cases: Sequence[CatalogCase], ids: Sequence[str]) -> None:
    available = FrozenOrderedSet(case.get("id") for case in declarations(cases))
    seen = set[str]()
    for identity in ids:
        if identity in seen:
            message = f"Index(DuplicateSelection({identity!r}))"
            raise MapError(message)
        if identity not in available:
            message = f"Index(UnknownCase({identity!r}))"
            raise MapError(message)
        seen.add(identity)


def selected_cases(
    cases: Sequence[CatalogCase], rules: Sequence[Rule], selection: Selection
) -> Sequence[CatalogCase]:
    if selection.rule is not None and all(
        rule.get("id") != selection.rule for rule in rules
    ):
        message = f"UnknownRule({selection.rule!r})"
        raise MapError(message)
    path_rules = FrozenOrderedSet(
        rule.get("id")
        for rule in rules
        if any(
            target.get("path") == selection.path
            for target in rule.get("targets")
        )
    )
    if selection.path is not None and not path_rules:
        message = f"UnknownPath({selection.path!r})"
        raise MapError(message)
    validate_case_ids(cases, selection.ids)

    selected = tuple(
        row
        for row in cases
        if matches(row.get("declaration"), selection, path_rules)
    )
    if not selected:
        message = "Index(Empty)"
        raise MapError(message)
    return selected


def matches(
    case: Case, selection: Selection, path_rules: FrozenOrderedSet[str]
) -> bool:
    rules = case.get("rules")
    return (
        (not selection.ids or case.get("id") in selection.ids)
        and (selection.rule is None or selection.rule in rules)
        and (
            selection.path is None or any(rule in path_rules for rule in rules)
        )
    )


def coordinates(source: Source) -> str:
    match source:
        case "cache-cut" | "played-continuation":
            return "row-local-cache"
        case "native-opportunity":
            return "within-video-native-opportunity"
        case "native-seed" | "native-record":
            return "native-fixture"
        case "native-sender-offer":
            return "native-sender-offer-cut"
        case "constructed-sender-offer":
            return "constructed-sender-offer-cut"
    assert_never(source)


def case_view(
    row: CatalogCase, floors: Mapping[str, Floor], rules: Sequence[Rule]
) -> CaseView:
    case = row.get("declaration")
    identity = case.get("id")
    match floors.get(identity):
        case None:
            message = f"Baseline(MissingCase({identity!r}))"
            raise MapError(message)
        case floor:
            pass
    start = case.get("start")
    view: CaseView = {
        "coordinates": coordinates(start.get("source")),
        "declaration": case,
        "reviewed_requirement": floor,
        "declared_relevance": tuple(
            rule for rule in rules if rule.get("id") in case.get("rules")
        ),
    }
    cut = row.get("first_compared_cut")
    if cut is not None:
        view.update(first_compared_cut=cut)
    return view


def map_report(
    catalog: Catalog, mapping: CodeMap, selection: Selection
) -> Report:
    floors = FrozenOrderedDict(
        (floor.get("id"), floor) for floor in catalog.get("floor")
    )
    rules = mapping.get("rule")
    return {
        "format": 1,
        "purpose": PURPOSE,
        "index_lock": catalog.get("index_lock"),
        "case": tuple(
            case_view(row, floors, rules)
            for row in selected_cases(catalog.get("case"), rules, selection)
        ),
    }
