from itertools import batched, islice
from typing import Final, Literal, NewType, assert_never, final

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, Steps, collected, do
lazy from std.collections import OrderedMapping, OrderedSequence, OrderedSet
lazy from std.result import Result

from sm_tools.core.repository.data import ReplayCaseId

MapPath = NewType("MapPath", str)
ReplayRuleId = NewType("ReplayRuleId", str)

type TomlValue = (
    str | int | bool | FrozenList[TomlValue] | FrozenOrderedDict[str, TomlValue]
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
    id: ReplayCaseId
    rules: FrozenList[ReplayRuleId]
    source: Source
    declaration: FrozenOrderedDict[str, TomlValue]
    first_compared_cut: int | None


@final
@record
class Floor:
    id: ReplayCaseId
    requirement: FrozenOrderedDict[str, TomlValue]


@final
@record
class Catalog:
    index_lock: str
    cases: FrozenList[Case]
    floors: FrozenList[Floor]


@final
@record
class Target:
    role: Role
    path: MapPath


@final
@record
class Rule:
    id: ReplayRuleId
    targets: FrozenList[Target]


@final
@record
class CodeMap:
    version: int
    rules: FrozenList[Rule]


@final
@record
class CaseView:
    coordinates: str
    case: Case
    floor: Floor
    relevance: FrozenList[Rule]


@final
@record
class Report:
    index_lock: str
    cases: FrozenList[CaseView]


@final
@record
class Selection:
    ids: FrozenList[ReplayCaseId]
    rule: ReplayRuleId | None
    path: MapPath | None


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


def options(arguments: OrderedSequence[str]) -> Result[Options, str]:
    match arguments:
        case ["map", index, *rest] if index.rstrip("/") and len(rest) % 2 == 0:
            return flags_for_index(index, rest=FrozenList.of(rest))
        case _:
            return Err(ARGUMENTS)


def flags_for_index(
    index: str,
    *,
    rest: OrderedSequence[str],
) -> Result[Options, str]:
    pairs = FrozenList.of(batched(rest, 2, strict=True))
    single = FrozenList.of(
        (flag, value) for flag, value in pairs if flag != "--case"
    )
    flags = FrozenOrderedDict(source=single)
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
                ids=FrozenList.of(
                    ReplayCaseId(value)
                    for flag, value in pairs
                    if flag == "--case"
                ),
                rule=ReplayRuleId(rule)
                if (rule := flags.get("--rule")) is not None
                else None,
                path=MapPath(path)
                if (path := flags.get("--path")) is not None
                else None,
            ),
        )
    )


def relative_target(path_text: str) -> bool:
    return all(part not in UNSAFE_COMPONENTS for part in path_text.split("/"))


def mapped_paths(mapping: CodeMap) -> OrderedSet[MapPath]:
    return FrozenOrderedSet.of(
        target.path for rule in mapping.rules for target in rule.targets
    )


def invalid_target(
    rule: Rule,
    *,
    valid_paths: OrderedSet[MapPath],
) -> str | None:
    paths = FrozenList.of(target.path for target in rule.targets)
    for index, path in enumerate(paths):
        match path in valid_paths, path in islice(paths, index):
            case False, _:
                return f"InvalidTarget({path!r})"
            case True, True:
                return f"DuplicateTarget({path!r})"
            case _:
                pass
    roles = FrozenOrderedSet.of(target.role for target in rule.targets)
    if "model" not in roles or "adapter" not in roles:
        return f"MissingRole({rule.id!r})"
    return None


def invalid_mapping(
    mapping: CodeMap,
    *,
    cases: OrderedSequence[Case],
    valid_paths: OrderedSet[MapPath],
) -> str | None:
    if mapping.version != 1:
        return "Format"
    inventory = FrozenOrderedSet.of(
        rule for case in cases for rule in case.rules
    )
    mapped = FrozenList.of(rule.id for rule in mapping.rules)
    for index, rule in enumerate(mapping.rules):
        if rule.id in islice(mapped, index):
            return f"DuplicateRule({rule.id!r})"
        if rule.id not in inventory:
            return f"UnknownRule({rule.id!r})"
        if reason := invalid_target(rule, valid_paths=valid_paths):
            return reason
    missing = min(inventory - FrozenOrderedSet.of(mapped), default=None)
    return f"MissingRule({missing!r})" if missing is not None else None


def case_id_error(
    identity: ReplayCaseId,
    *,
    available: OrderedSet[ReplayCaseId],
    prior: OrderedSequence[ReplayCaseId],
) -> str | None:
    match identity in prior, identity in available:
        case True, _:
            return f"Index(DuplicateSelection({identity!r}))"
        case False, False:
            return f"Index(UnknownCase({identity!r}))"
        case _:
            return None


def invalid_case_ids(
    cases: OrderedSequence[Case],
    *,
    ids: OrderedSequence[ReplayCaseId],
) -> str | None:
    available = FrozenOrderedSet.of(case.id for case in cases)
    for index, identity in enumerate(ids):
        prior = FrozenList.of(islice(ids, index))
        reason = case_id_error(identity, available=available, prior=prior)
        if reason is not None:
            return reason
    return None


def selected_cases(
    cases: OrderedSequence[Case],
    *,
    rules: OrderedSequence[Rule],
    selection: Selection,
) -> Result[FrozenList[Case], str]:
    if selection.rule is not None and all(
        rule.id != selection.rule for rule in rules
    ):
        return Err(f"UnknownRule({selection.rule!r})")
    path_rules = FrozenOrderedSet.of(
        rule.id
        for rule in rules
        if any(target.path == selection.path for target in rule.targets)
    )
    if selection.path is not None and not path_rules:
        return Err(f"UnknownPath({selection.path!r})")
    if reason := invalid_case_ids(cases, ids=selection.ids):
        return Err(reason)
    selected = FrozenList.of(
        case
        for case in cases
        if matches(case, selection=selection, path_rules=path_rules)
    )
    return Ok(selected) if selected else Err("Index(Empty)")


def matches(
    case: Case,
    *,
    selection: Selection,
    path_rules: OrderedSet[ReplayRuleId],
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
    case: Case,
    *,
    floors: OrderedMapping[ReplayCaseId, Floor],
    rules: OrderedSequence[Rule],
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
            relevance=FrozenList.of(
                rule for rule in rules if rule.id in case.rules
            ),
        )
    )


@do
def map_report(
    catalog: Catalog,
    *,
    mapping: CodeMap,
    selection: Selection,
) -> Steps[Report, str]:
    floors = FrozenOrderedDict.of_pairs(
        (floor.id, floor) for floor in catalog.floors
    )
    rules = mapping.rules

    cases = yield from selected_cases(
        catalog.cases, rules=rules, selection=selection
    )
    views = yield from collected(
        case_view(case, floors=floors, rules=rules) for case in cases
    )
    return Report(index_lock=catalog.index_lock, cases=views)
