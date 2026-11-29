import tomllib
from dataclasses import dataclass, replace
from typing import cast
lazy from collections.abc import Mapping, Sequence

from ordered import FrozenList, FrozenOrderedSet

from sm_tools.ci.core.decoded import array, table, text
from sm_tools.ci.core.proof import quoted

USAGE = """usage: stack show GROUP | restack GROUP [--from BRANCH] | land GROUP

A group's rounds as one stack of lane branches, bottom first, each built on the one below, in
$TEMP/collab/stacks/GROUP.toml: `base` (default origin/main) and one [[step]] per branch with its
`branch`, and for landing its `title` and `body` (a file), optionally its `issue`. A shared file
changes once per step, never in two parallel branches.

show: each step's branch, head, whether a full gate proved its tree and whether it is on main.

restack: rebases each step above BRANCH (every step without --from) onto the step below's
current head, in the step's own worktree, then runs `gate --full` there over the step below. It
stops at the first conflict, failed gate or worktree another process holds, naming the step; a
step whose tree didn't change reuses its proof. It records each step's new base in the file.

land: lands the steps bottom-up, each as its own landing (`land GROUP-N BRANCH`) once the one
below is on main, so each landing's proof is over main and its PR shows only its step. It stops
at the first step that doesn't land, with the steps below it landed."""
DEFAULT_BASE = "origin/main"


class StackError(ValueError):
    pass


@dataclass(frozen=True, slots=True)
class Step:
    branch: str
    title: str = ""
    body: str = ""
    issue: str = ""
    onto: str = ""


@dataclass(frozen=True, slots=True)
class Stack:
    base: str
    steps: FrozenList[Step]


def optional(fields: Mapping[str, object], name: str) -> str:
    value = fields.get(name, "")
    try:
        return text(value)
    except TypeError as error:
        message = f"stack: {name}: {error}"
        raise StackError(message) from error


def step_of(value: object) -> Step:
    try:
        fields = table(value)
    except TypeError as error:
        message = f"stack: step: {error}"
        raise StackError(message) from error
    branch = optional(fields, "branch")
    if not branch:
        message = "stack: a step has no branch"
        raise StackError(message)
    return Step(
        branch,
        optional(fields, "title"),
        optional(fields, "body"),
        optional(fields, "issue"),
        optional(fields, "onto"),
    )


def from_toml(source: str) -> Stack:
    try:
        found = cast("Mapping[str, object]", tomllib.loads(source))
    except tomllib.TOMLDecodeError as error:
        message = f"stack: not TOML: {error}"
        raise StackError(message) from error
    try:
        steps = FrozenList(
            step_of(each) for each in array(found.get("step", []))
        )
    except TypeError as error:
        message = f"stack: step: {error}"
        raise StackError(message) from error
    if not steps:
        message = "stack: no steps"
        raise StackError(message)
    branches = FrozenList(step.branch for step in steps)
    if len(FrozenOrderedSet(branches)) != len(branches):
        message = "stack: a branch is in it twice"
        raise StackError(message)
    return Stack(optional(found, "base") or DEFAULT_BASE, steps)


def to_toml(stack: Stack) -> str:
    def step_lines(step: Step) -> str:
        pairs = (
            ("branch", step.branch),
            ("title", step.title),
            ("body", step.body),
            ("issue", step.issue),
            ("onto", step.onto),
        )
        return "".join(
            f"{name} = {quoted(value)}\n" for name, value in pairs if value
        )

    return f"base = {quoted(stack.base)}\n" + "".join(
        f"\n[[step]]\n{step_lines(step)}" for step in stack.steps
    )


def above(stack: Stack, start: str | None) -> range:
    if start is None:
        return range(len(stack.steps))
    for index, step in enumerate(stack.steps):
        if step.branch == start:
            return range(index + 1, len(stack.steps))
    message = f"stack: {start} is not a step of this stack"
    raise StackError(message)


def lower(stack: Stack, index: int) -> str:
    return stack.base if index == 0 else stack.steps[index - 1].branch


def moved(stack: Stack, index: int, onto: str) -> Stack:
    return replace(
        stack,
        steps=FrozenList(
            replace(step, onto=onto) if place == index else step
            for place, step in enumerate(stack.steps)
        ),
    )


def landing_name(group: str, index: int) -> str:
    return f"{group}-{index + 1}"


def unlandable(step: Step) -> str | None:
    if not step.title or not step.body:
        return f"stack: {step.branch} has no title or body to land with"
    return None


def show_row(step: Step, head: str, *, proved: bool, on_main: bool) -> str:
    states = (
        "on main" if on_main else "not on main",
        "proved" if proved else "unproved",
    )
    return f"{step.branch}  {head[:9] or 'missing'}  {'  '.join(states)}"


def conflict(step: Step, worktree: str) -> str:
    return (
        f"stack: {step.branch} conflicts with the step below; resolve it in"
        f" {worktree}, run git rebase --continue, then stack restack again from"
        f" the step below it"
    )


def restacked(step: Step, line: str) -> str:
    return f"restacked {step.branch}: {line}"


def landed_steps(names: Sequence[str]) -> str:
    return f"landed {', '.join(names) or 'nothing'}"
