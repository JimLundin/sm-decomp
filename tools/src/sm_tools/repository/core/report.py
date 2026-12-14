from itertools import batched, islice
from typing import Final, Literal, assert_never, final
lazy from collections.abc import Container, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, collected
lazy from std.result import Result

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
type Role = Literal["model", "adapter", "navigation"]


@final
@record
class Case:
    id: str
    rules: Sequence[str]
    source: Source
    declaration: Mapping[str, TomlValue]
    first_compared_cut: int | None


@final
@record
class Floor:
    id: str
    requirement: Mapping[str, TomlValue]


@final
@record
class Catalog:
    index_lock: str
    cases: Sequence[Case]
    floors: Sequence[Floor]


@final
@record
class Target:
    role: Role
    path: str


@final
@record
class Rule:
    id: str
    targets: Sequence[Target]


@final
@record
class CodeMap:
    version: int
    rules: Sequence[Rule]


@final
@record
class CaseView:
    coordinates: str
    case: Case
    floor: Floor
    relevance: Sequence[Rule]


@final
@record
class Report:
    index_lock: str
    cases: Sequence[CaseView]


@final
@record
class Selection:
    ids: Sequence[str]
    rule: str | None
    path: str | None


@final
@record
class Options:
    index: str
    mapping: str | None
    baseline: str | None
    repo: str
    selection: Selection


PURPOSE: Final = (
    "Declared navigation and reviewed requirements; no replay executed; "
    "no exhaustive impact or dynamic coverage claim; complete index remains required for landing"
)

FLAGS: Final = ("--mapping", "--baseline", "--repo", "--rule", "--path")
ARGUMENTS: Final = "Arguments"
MISSING: Final = "Missing"
UNSAFE_COMPONENTS: Final = ("", ".", "..")


def options(arguments: Sequence[str]) -> Result[Options, str]:
    match arguments:
        case ["map", index, *rest] if index.rstrip("/") and len(rest) % 2 == 0:
            return flags_for_index(index, rest=rest)
        case _:
            return Err(ARGUMENTS)


def flags_for_index(index: str, *, rest: Sequence[str]) -> Result[Options, str]:
    pairs = FrozenList(
        (flag, value)
        for pair in batched(rest, 2)
        if len(pair) == 2
        for flag, value in (pair,)
    )
    single = FrozenList(
        (flag, value) for flag, value in pairs if flag != "--case"
    )
    flags = FrozenOrderedDict(single)
    if len(flags) != len(single) or any(flag not in FLAGS for flag in flags):
        return Err(ARGUMENTS)
    repo = flags.get("--repo", ".")
    if not repo:
        return Err(MISSING)
    return Ok(
        Options(
            index=index,
            mapping=flags.get("--mapping"),
            baseline=flags.get("--baseline"),
            repo=repo,
            selection=Selection(
                ids=FrozenList(
                    value for flag, value in pairs if flag == "--case"
                ),
                rule=flags.get("--rule"),
                path=flags.get("--path"),
            ),
        )
    )


def relative_target(path: str) -> bool:
    return all(part not in UNSAFE_COMPONENTS for part in path.split("/"))


def mapped_paths(mapping: CodeMap) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        target.path for rule in mapping.rules for target in rule.targets
    )


def invalid_target(rule: Rule, *, valid_paths: Container[str]) -> str | None:
    paths = FrozenList(target.path for target in rule.targets)
    for index, path in enumerate(paths):
        match path in valid_paths, path in islice(paths, index):
            case False, _:
                return f"InvalidTarget({path!r})"
            case True, True:
                return f"DuplicateTarget({path!r})"
            case _:
                pass
    roles = FrozenOrderedSet(target.role for target in rule.targets)
    if "model" not in roles or "adapter" not in roles:
        return f"MissingRole({rule.id!r})"
    return None


def invalid_mapping(
    mapping: CodeMap,
    *,
    cases: Sequence[Case],
    valid_paths: Container[str],
) -> str | None:
    if mapping.version != 1:
        return "Format"
    inventory = FrozenOrderedSet(rule for case in cases for rule in case.rules)
    mapped = FrozenList(rule.id for rule in mapping.rules)
    for index, rule in enumerate(mapping.rules):
        if rule.id in islice(mapped, index):
            return f"DuplicateRule({rule.id!r})"
        if rule.id not in inventory:
            return f"UnknownRule({rule.id!r})"
        if reason := invalid_target(rule, valid_paths=valid_paths):
            return reason
    missing = min(inventory - FrozenOrderedSet(mapped), default=None)
    return f"MissingRule({missing!r})" if missing is not None else None


def case_id_error(
    identity: str, *, available: Container[str], prior: Sequence[str]
) -> str | None:
    match identity in prior, identity in available:
        case True, _:
            return f"Index(DuplicateSelection({identity!r}))"
        case False, False:
            return f"Index(UnknownCase({identity!r}))"
        case _:
            return None


def invalid_case_ids(
    cases: Sequence[Case], *, ids: Sequence[str]
) -> str | None:
    available = FrozenOrderedSet(case.id for case in cases)
    return next(
        (
            reason
            for index, identity in enumerate(ids)
            if (
                reason := case_id_error(
                    identity,
                    available=available,
                    prior=FrozenList(islice(ids, index)),
                )
            )
            is not None
        ),
        None,
    )


def selected_cases(
    cases: Sequence[Case], *, rules: Sequence[Rule], selection: Selection
) -> Result[FrozenList[Case], str]:
    if selection.rule is not None and all(
        rule.id != selection.rule for rule in rules
    ):
        return Err(f"UnknownRule({selection.rule!r})")
    path_rules = FrozenOrderedSet(
        rule.id
        for rule in rules
        if any(target.path == selection.path for target in rule.targets)
    )
    if selection.path is not None and not path_rules:
        return Err(f"UnknownPath({selection.path!r})")
    if reason := invalid_case_ids(cases, ids=selection.ids):
        return Err(reason)
    selected = FrozenList(
        case
        for case in cases
        if matches(case, selection=selection, path_rules=path_rules)
    )
    return Ok(selected) if selected else Err("Index(Empty)")


def matches(
    case: Case, *, selection: Selection, path_rules: Container[str]
) -> bool:
    return (
        (not selection.ids or case.id in selection.ids)
        and (selection.rule is None or selection.rule in case.rules)
        and (
            selection.path is None
            or any(rule in path_rules for rule in case.rules)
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
        case _:
            assert_never(source)


def case_view(
    case: Case, *, floors: Mapping[str, Floor], rules: Sequence[Rule]
) -> Result[CaseView, str]:
    match floors.get(case.id):
        case None:
            return Err(f"Baseline(MissingCase({case.id!r}))")
        case floor:
            pass
    return Ok(
        CaseView(
            coordinates=coordinates(case.source),
            case=case,
            floor=floor,
            relevance=FrozenList(
                rule for rule in rules if rule.id in case.rules
            ),
        )
    )


def map_report(
    catalog: Catalog, *, mapping: CodeMap, selection: Selection
) -> Result[Report, str]:
    floors = FrozenOrderedDict((floor.id, floor) for floor in catalog.floors)
    rules = mapping.rules

    def with_cases(views: Sequence[CaseView]) -> Report:
        return Report(index_lock=catalog.index_lock, cases=views)

    match selected := selected_cases(
        catalog.cases, rules=rules, selection=selection
    ):
        case Err(reason):
            return Err(reason)
        case Ok(cases):
            return (
                collected(
                    case_view(case, floors=floors, rules=rules)
                    for case in cases
                )
                >> with_cases
            )
        case _:
            assert_never(selected)
