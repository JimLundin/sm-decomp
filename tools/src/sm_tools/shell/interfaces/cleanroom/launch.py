from enum import Enum
from pathlib import Path
from shlex import join, quote
from subprocess import SubprocessError
from typing import Final, NotRequired, TypedDict, assert_never, final

from msgspec.json import encode
from std.collections import FrozenList
from std.record import record
from std.result import Err, catching

from sm_tools.core.cleanroom.confine import Role, deny_rules
from sm_tools.shell.application.decoding import decoded, toml_bytes
from sm_tools.shell.application.io import (
    absolute_path,
    file_task,
    read_bytes,
    resolved,
)
from sm_tools.shell.interfaces.cleanroom.claude_review import run_reviewer
from sm_tools.shell.interfaces.cleanroom.codex_launch import (
    MODEL,
    PROFILE,
    run_codex,
)
from sm_tools.shell.interfaces.cleanroom.codex_projection import (
    WORKSPACE,
    Projection,
    project,
    verify_lane,
)
from sm_tools.shell.interfaces.lane.worktree import add_lane

CONFINED: Final = Path("tools/cleanroom/confined.toml")
TOOLCHAIN: Final = FrozenList(("~/.cargo", "~/.rustup"))


class Provider(Enum):
    CLAUDE = "claude"
    CODEX = "codex"


@final
@record
class Lane:
    role: Role
    branch: str
    worktree: Path
    base: str
    brief: Path


@final
@record
class Options:
    provider: Provider
    crates: FrozenList[str]
    execute: bool


DEFAULT: Final = Options(
    provider=Provider.CLAUDE, crates=FrozenList(), execute=False
)


@final
@record
class RoleDenial:
    deny: FrozenList[str]


@final
@record
class Confined:
    shared: FrozenList[str]
    visible: FrozenList[str]
    commands: FrozenList[str]
    implementer: RoleDenial
    reviewer: RoleDenial


Permissions: Final = TypedDict(
    "Permissions",
    {
        "deny": FrozenList[str],
        "defaultMode": str,
        "blockReadsOutsideWorkingDirectories": bool,
        "blockWritesOutsideWorkingDirectories": bool,
    },
    closed=True,
)

Filesystem: Final = TypedDict(
    "Filesystem",
    {"allowRead": FrozenList[str], "denyWrite": NotRequired[FrozenList[str]]},
    closed=True,
)

Sandbox: Final = TypedDict(
    "Sandbox",
    {
        "filesystem": Filesystem,
        "enabled": bool,
        "failIfUnavailable": bool,
        "allowUnsandboxedCommands": bool,
        "autoAllowBashIfSandboxed": bool,
    },
    closed=True,
)


Settings: Final = TypedDict(
    "Settings",
    {
        "permissions": Permissions,
        "sandbox": Sandbox,
        "disableAllHooks": NotRequired[bool],
    },
    closed=True,
)


def denied(confined: Confined, role: Role) -> FrozenList[str]:
    match role:
        case Role.IMPLEMENTER:
            own = confined.implementer
        case Role.REVIEWER:
            own = confined.reviewer
        case _:
            assert_never(role)
    return FrozenList((*confined.shared, *own.deny))


def settings(confined: Confined, role: Role, *, worktree: Path) -> bytes:
    denied_rules = deny_rules(
        str(worktree), denied(confined, role), commands=confined.commands
    )
    if role is Role.REVIEWER:
        rules = FrozenList((
            *denied_rules,
            "Bash",
            "Edit",
            "Write",
            "NotebookEdit",
        ))
        filesystem = Filesystem(
            allowRead=FrozenList(("/rust", "/cargo")),
            denyWrite=FrozenList((str(worktree),)),
        )
        mode = "dontAsk"
    else:
        rules = denied_rules
        filesystem = Filesystem(allowRead=TOOLCHAIN)
        mode = "acceptEdits"
    permissions = Permissions(
        deny=rules,
        defaultMode=mode,
        blockReadsOutsideWorkingDirectories=True,
        blockWritesOutsideWorkingDirectories=True,
    )
    sandbox = Sandbox(
        filesystem=filesystem,
        enabled=True,
        failIfUnavailable=True,
        allowUnsandboxedCommands=False,
        autoAllowBashIfSandboxed=True,
    )
    if role is Role.REVIEWER:
        return encode(
            Settings(
                permissions=permissions, sandbox=sandbox, disableAllHooks=True
            )
        )
    return encode(Settings(permissions=permissions, sandbox=sandbox))


def settings_path(worktree: Path) -> Path:
    return worktree.with_name(f"{worktree.name}.settings.json")


def policy() -> Confined:
    raw = read_bytes(CONFINED)
    document = toml_bytes(raw, schema=Confined)
    return decoded(document, str(CONFINED))


def write_settings(role: Role, worktree: Path) -> Path:
    confined = policy()
    written = settings_path(worktree)
    _ = written.write_bytes(settings(confined, role, worktree=worktree))
    return written


def launch(lane: Lane, *, options: Options = DEFAULT) -> tuple[str, bool]:
    if options.provider is Provider.CLAUDE and options.crates:
        message = "--write-crate is only supported for Codex"
        raise ValueError(message)
    if options.provider is Provider.CODEX or lane.role is Role.REVIEWER:
        match result := confined_plan(lane, options=options):
            case Err():
                return (
                    f"LAUNCH STOPPED: {options.provider.value} confinement unavailable ({result.error}).\n",
                    True,
                )
            case _:
                return result.value
    if options.execute:
        message = "--run is only supported for Codex and Claude blind review"
        raise ValueError(message)
    absolute = absolute_path(lane.worktree)
    if add_lane(
        lane.branch, path=absolute, base=lane.base, issues=FrozenList()
    ):
        return f"LAUNCH STOPPED: no worktree at {absolute}\n", True
    command = join((
        "claude",
        "-p",
        "--settings",
        str(write_settings(lane.role, absolute)),
    ))
    location = str(absolute_path(lane.brief))
    brief_path = quote(location)
    return (f"cd {quote(str(absolute))} && {command} < {brief_path}\n", False)


@catching(OSError, SubprocessError, ValueError)
def confined_plan(lane: Lane, *, options: Options) -> tuple[str, bool]:
    absolute = absolute_path(lane.worktree)
    if (
        options.provider is Provider.CLAUDE
        and not options.execute
        and not file_task(absolute.exists)
    ) and add_lane(
        lane.branch, path=absolute, base=lane.base, issues=FrozenList()
    ):
        message = f"could not create reviewer worktree at {absolute}"
        raise ValueError(message)
    worktree = resolved(absolute, strict=True)
    revision = verify_lane(worktree, lane.branch, base=lane.base)
    confined = policy()
    projection = project(
        worktree,
        lane.role,
        deny=denied(confined, lane.role),
        allow=confined.visible,
        crates=options.crates,
    )
    payload = absolute_path(lane.brief)
    status = execute_confined(
        worktree,
        projection,
        confined=confined,
        options=options,
        brief=payload if options.execute else None,
    )
    if options.execute:
        return (
            ("", False)
            if status == 0
            else (
                f"{options.provider.value} exited with status {status}.\n",
                True,
            )
        )
    command = join((
        "uv",
        "run",
        "--locked",
        "--project",
        "tools",
        "cleanroom",
        "launch",
        "--provider",
        options.provider.value,
        lane.role.value,
        lane.branch,
        str(worktree),
        revision,
        str(payload),
        *(
            part
            for crate in options.crates
            for part in ("--write-crate", crate)
        ),
        "--run",
    ))
    detail = (
        f"Codex model {MODEL} with permissions profile {PROFILE}.\n"
        if options.provider is Provider.CODEX
        else "Claude blind review uses read-only tools.\n"
    )
    return (
        (
            f"{options.provider.value} synthetic confinement checks passed.\n"
            f"{detail}"
            f"Operator launch command: {command}\n"
        ),
        False,
    )


def execute_confined(
    worktree: Path,
    projection: Projection,
    *,
    confined: Confined,
    options: Options,
    brief: Path | None,
) -> int:
    if options.provider is Provider.CODEX:
        return run_codex(
            worktree, projection, commands=confined.commands, brief=brief
        )
    encoded = settings(confined, Role.REVIEWER, worktree=WORKSPACE)
    return run_reviewer(worktree, projection, encoded=encoded, brief=brief)
