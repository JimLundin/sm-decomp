import os
import subprocess
import sys
from pathlib import Path
lazy from collections.abc import Sequence

from ordered import FrozenList

from sm_tools.ci.core.proof import ProofError
from sm_tools.ci.core.proof import from_toml as proof_from_toml
from sm_tools.lane.core.land import (
    FULL_GATE,
    LandingError,
    gate_line,
    on,
    worktrees,
)
from sm_tools.lane.core.stack import (
    USAGE,
    Stack,
    StackError,
    above,
    conflict,
    from_toml,
    landed_steps,
    landing_name,
    lower,
    moved,
    restacked,
    show_row,
    to_toml,
    unlandable,
)
from sm_tools.lane.shell.gate import passes
from sm_tools.lane.shell.land import Gh, Landing, land, wait_a_poll
from sm_tools.lane.shell.scratch import scratch
from sm_tools.lane.shell.worktree import held
from sm_tools.shell.process import git


def stack_file(group: str) -> Path:
    return scratch() / "collab" / "stacks" / f"{group}.toml"


def read(group: str) -> Stack:
    path = stack_file(group)
    try:
        return from_toml(path.read_text(encoding="utf-8"))
    except FileNotFoundError as error:
        message = f"stack: no stack file {path}"
        raise StackError(message) from error


def write(group: str, stack: Stack) -> None:
    path = stack_file(group)
    staged = path.with_suffix(".toml.new")
    _ = staged.write_text(to_toml(stack), encoding="utf-8")
    _ = staged.replace(path)


def out(*arguments: str, cwd: Path | None = None) -> str:
    done = git(*arguments, cwd=cwd)
    if done.returncode:
        message = f"git {' '.join(arguments)}: {done.stderr.strip()}"
        raise StackError(message)
    return done.stdout.strip()


def repo() -> Path:
    common = out("rev-parse", "--path-format=absolute", "--git-common-dir")
    return Path(common).parent


def checkout_of(root: Path, branch: str) -> Path:
    found = worktrees(out("worktree", "list", "--porcelain", cwd=root))
    if branch not in found:
        message = f"stack: {branch} is checked out in no worktree"
        raise StackError(message)
    return Path(found[branch])


def proved_trees() -> FrozenList[str]:
    found: list[str] = []
    for path in passes().glob("*.proof.toml"):
        try:
            found.append(proof_from_toml(path.read_text(encoding="utf-8")).tree)
        except OSError, ProofError:
            continue
    return FrozenList(found)


def landed(root: Path, branch: str) -> bool:
    cherry = git("cherry", "origin/main", branch, cwd=root)
    return not cherry.returncode and on(cherry.stdout)


def show(group: str) -> int:
    stack = read(group)
    root = repo()
    trees = proved_trees()
    for step in stack.steps:
        head = git(
            "rev-parse", "-q", "--verify", step.branch, cwd=root
        ).stdout.strip()
        tree = git(
            "rev-parse", "-q", "--verify", f"{step.branch}^{{tree}}", cwd=root
        )
        print(
            show_row(
                step,
                head,
                proved=tree.stdout.strip() in trees,
                on_main=landed(root, step.branch),
            )
        )
    return 0


def full_gate(worktree: Path, base: str, gate: Sequence[str]) -> str:
    done = subprocess.run(
        gate,
        cwd=worktree,
        env={**os.environ, "SM_GATE_BASE": base},
        capture_output=True,
        text=True,
        check=False,
    )
    try:
        return gate_line(done.returncode, done.stdout, done.stderr).line
    except LandingError as error:
        raise StackError(str(error)) from error


def restack(
    group: str, start: str | None, gate: Sequence[str] = FULL_GATE
) -> int:
    stack = read(group)
    root = repo()
    for index in above(stack, start):
        step = stack.steps[index]
        worktree = checkout_of(root, step.branch)
        if reason := held(worktree):
            message = f"stack: {step.branch} in {worktree}: {reason}"
            raise StackError(message)
        new = out("rev-parse", lower(stack, index), cwd=root)
        old = step.onto or out(
            "merge-base", lower(stack, index), step.branch, cwd=root
        )
        if git("rebase", "-q", "--onto", new, old, cwd=worktree).returncode:
            raise StackError(conflict(step, str(worktree)))
        stack = moved(stack, index, new)
        write(group, stack)
        print(restacked(step, full_gate(worktree, new, gate)), flush=True)
    return 0


def land_all(group: str) -> int:
    stack = read(group)
    root = repo()
    names: list[str] = []
    for index, step in enumerate(stack.steps):
        if landed(root, step.branch):
            continue
        if reason := unlandable(step):
            print(landed_steps(names))
            raise StackError(reason)
        landing = Landing(
            root,
            landing_name(group, index),
            FrozenList((step.branch,)),
            None,
            step.title,
            Path(step.body),
        )
        try:
            land(landing, Gh(), FULL_GATE, wait_a_poll)
        except LandingError as error:
            print(landed_steps(names))
            message = f"stack: {step.branch} did not land: {error}"
            raise StackError(message) from error
        names.append(landing.name)
    print(landed_steps(names))
    return 0


def dispatch(arguments: Sequence[str]) -> int:
    match tuple(arguments):
        case ("show", group):
            return show(group)
        case ("restack", group):
            return restack(group, None)
        case ("restack", group, "--from", branch):
            return restack(group, branch)
        case ("land", group):
            return land_all(group)
        case _:
            print(USAGE, file=sys.stderr)
            return 2


def run(arguments: Sequence[str]) -> int:
    try:
        return dispatch(arguments)
    except StackError as error:
        print(error, file=sys.stderr)
        return 1


def main() -> int:
    return run(sys.argv[1:])
