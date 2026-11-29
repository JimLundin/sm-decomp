import tomllib
from dataclasses import dataclass, replace
from itertools import starmap
from typing import cast
lazy from collections.abc import Mapping, Sequence

from ordered import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.decoded import table
from sm_tools.ci.core.proof import quoted

USAGE = """usage: lanes status | add NAME ROLE BRANCH [FIELD=VALUE...] | set NAME FIELD=VALUE...
       | end NAME | stop NAME|BRANCH

The ledger of the lanes in flight, at $TEMP/collab/ledger.toml. Each item names its role, branch,
group, issue, worktree, confined lane folder, sub-agent, check-in in minutes (default 30), state
(running, waiting or ended) and a note; add and set take those as FIELD=VALUE.

status: one row per item that hasn't ended, with its last activity: the newest of its branch's tip
commit, here and on origin, a file under its worktree outside target/, its live gate (now) and its
lane folder's transcript or scan log. An item quiet past its check-in is SILENT. An ended item
whose worktree holds uncommitted changes or commits origin lacks is DIRTY.

stop: the one item whose name or branch it names: SIGTERM to the gate running in its worktree,
and the sub-agent the root stops, with its role and branch. A name that matches no item, or
several, stops nothing."""
FIELDS = FrozenList((
    "role",
    "branch",
    "group",
    "issue",
    "worktree",
    "lane_folder",
    "agent",
    "check_in",
    "state",
    "note",
))
STATES = FrozenList(("running", "waiting", "ended"))
REQUIRED = FrozenList(("role", "branch"))
CHECK_IN = 30
MINUTE = 60


class LedgerError(ValueError):
    pass


@dataclass(frozen=True, slots=True)
class Item:
    name: str
    role: str
    branch: str
    group: str = ""
    issue: str = ""
    worktree: str = ""
    lane_folder: str = ""
    agent: str = ""
    check_in: int = CHECK_IN
    state: str = "running"
    note: str = ""


@dataclass(frozen=True, slots=True)
class Activity:
    newest: float | None
    gate: int | None
    dirty: str | None


def item_of(name: str, value: object) -> Item:
    try:
        fields = table(value)
    except TypeError as error:
        message = f"ledger: {name}: {error}"
        raise LedgerError(message) from error
    if unknown := FrozenList(key for key in fields if key not in FIELDS):
        message = f"ledger: {name}: unknown fields {', '.join(unknown)}"
        raise LedgerError(message)
    return with_fields(
        Item(name, "", ""),
        FrozenOrderedDict((key, str(fields[key])) for key in fields),
    )


def from_toml(source: str) -> FrozenList[Item]:
    try:
        found = tomllib.loads(source)
    except tomllib.TOMLDecodeError as error:
        message = f"ledger: not TOML: {error}"
        raise LedgerError(message) from error
    try:
        items = table(cast("object", found.get("item", {})))
    except TypeError as error:
        message = f"ledger: item: {error}"
        raise LedgerError(message) from error
    return FrozenList(starmap(item_of, items.items()))


def values(item: Item) -> FrozenOrderedDict[str, str]:
    texts = (
        ("role", item.role),
        ("branch", item.branch),
        ("group", item.group),
        ("issue", item.issue),
        ("worktree", item.worktree),
        ("lane_folder", item.lane_folder),
        ("agent", item.agent),
        ("state", item.state),
        ("note", item.note),
    )
    return FrozenOrderedDict((
        *(
            (name, quoted(value))
            for name, value in texts
            if value or name in REQUIRED
        ),
        ("check_in", str(item.check_in)),
    ))


def to_toml(items: Sequence[Item]) -> str:
    return "".join(
        f"[item.{quoted(item.name)}]\n"
        + "".join(f"{name} = {value}\n" for name, value in values(item).items())
        + "\n"
        for item in items
    )


def assignments(pairs: Sequence[str]) -> FrozenOrderedDict[str, str]:
    found: dict[str, str] = {}
    for pair in pairs:
        name, equals, value = pair.partition("=")
        if not equals or name not in FIELDS:
            message = f"lanes: {pair!r} is not FIELD=VALUE with a field of {', '.join(FIELDS)}"
            raise LedgerError(message)
        found[name] = value
    return FrozenOrderedDict(found)


def with_fields(item: Item, fields: Mapping[str, str]) -> Item:
    if "state" in fields and fields["state"] not in STATES:
        message = f"lanes: state {fields['state']!r} is not one of {', '.join(STATES)}"
        raise LedgerError(message)
    if "check_in" in fields and not fields["check_in"].isdigit():
        message = f"lanes: check_in {fields['check_in']!r} is not whole minutes"
        raise LedgerError(message)
    text = FrozenOrderedDict(
        (name, value) for name, value in fields.items() if name != "check_in"
    )
    changed = replace(item, **text)
    if "check_in" in fields:
        return replace(changed, check_in=int(fields["check_in"]))
    return changed


def added(items: Sequence[Item], item: Item) -> FrozenList[Item]:
    if any(each.name == item.name for each in items):
        message = f"lanes: {item.name} is already in the ledger"
        raise LedgerError(message)
    return FrozenList((*items, item))


def updated(
    items: Sequence[Item], name: str, fields: Mapping[str, str]
) -> FrozenList[Item]:
    if not any(each.name == name for each in items):
        message = f"lanes: no item {name}"
        raise LedgerError(message)
    return FrozenList(
        with_fields(each, fields) if each.name == name else each
        for each in items
    )


def chosen(items: Sequence[Item], target: str) -> Item:
    matches = FrozenList(
        each for each in items if target in {each.name, each.branch}
    )
    if len(matches) != 1:
        found = ", ".join(each.name for each in matches) or "none"
        message = f"lanes: {target} names {len(matches)} items ({found}); stopped nothing"
        raise LedgerError(message)
    return matches[0]


def age(seconds: float) -> str:
    minutes = int(seconds // MINUTE)
    if minutes < MINUTE:
        return f"{minutes}m"
    return f"{minutes // MINUTE}h{minutes % MINUTE:02d}m"


def mark(item: Item, activity: Activity, now: float) -> str:
    if item.state == "ended":
        return f"DIRTY: {activity.dirty}" if activity.dirty else ""
    if activity.gate is not None:
        return f"gate {activity.gate} running"
    if (
        activity.newest is None
        or now - activity.newest > item.check_in * MINUTE
    ):
        return "SILENT"
    return ""


def row(item: Item, activity: Activity, now: float) -> str:
    seen = (
        "now"
        if activity.gate is not None
        else age(now - activity.newest)
        if activity.newest is not None
        else "never"
    )
    shown = (
        item.name,
        item.role,
        item.group or "-",
        item.branch,
        item.state,
        seen,
        mark(item, activity, now),
    )
    return "  ".join(part for part in shown if part).rstrip()


def shown(item: Item, activity: Activity) -> bool:
    return item.state != "ended" or activity.dirty is not None


def stopping(item: Item, gate: int | None) -> FrozenList[str]:
    return FrozenList((
        f"stopped gate {gate} in {item.worktree}"
        if gate is not None
        else f"no gate runs in {item.worktree or 'its worktree'}",
        f"stop agent {item.agent}: {item.role} on {item.branch}"
        if item.agent
        else f"{item.name} names no agent: stop the {item.role} on {item.branch} by hand",
    ))
