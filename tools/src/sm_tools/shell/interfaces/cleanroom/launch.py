from pathlib import Path
from shlex import join, quote
from typing import Final, TypedDict, assert_never, final

from msgspec.json import encode
from std.collections import FrozenList
from std.record import record

from sm_tools.core.cleanroom.confine import Role, deny_rules
from sm_tools.shell.application.decoding import decoded, toml_bytes
from sm_tools.shell.application.io import absolute_path, read_bytes
from sm_tools.shell.interfaces.lane.worktree import add_lane

CONFINED: Final = Path("tools/cleanroom/confined.toml")
TOOLCHAIN: Final = FrozenList(("~/.cargo", "~/.rustup"))


@final
@record
class RoleDenial:
    deny: FrozenList[str]


@final
@record
class Confined:
    shared: FrozenList[str]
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
    {"allowRead": FrozenList[str]},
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
    {"permissions": Permissions, "sandbox": Sandbox},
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
    rules = deny_rules(
        str(worktree), denied(confined, role), commands=confined.commands
    )
    filesystem = Filesystem(allowRead=TOOLCHAIN)
    config = Settings(
        permissions=Permissions(
            deny=rules,
            defaultMode="acceptEdits",
            blockReadsOutsideWorkingDirectories=True,
            blockWritesOutsideWorkingDirectories=True,
        ),
        sandbox=Sandbox(
            filesystem=filesystem,
            enabled=True,
            failIfUnavailable=True,
            allowUnsandboxedCommands=False,
            autoAllowBashIfSandboxed=True,
        ),
    )
    return encode(config)


def settings_path(worktree: Path) -> Path:
    return worktree.with_name(f"{worktree.name}.settings.json")


def write_settings(role: Role, worktree: Path) -> Path:
    text = read_bytes(CONFINED)
    confined = decoded(toml_bytes(text, schema=Confined), str(CONFINED))
    written = settings_path(worktree)
    _ = written.write_bytes(settings(confined, role, worktree=worktree))
    return written


def launch(
    role: Role,
    branch: str,
    *,
    worktree: Path,
    base: str,
    brief: Path,
) -> tuple[str, bool]:
    absolute = absolute_path(worktree)
    if add_lane(branch, path=absolute, base=base, issues=FrozenList()):
        return f"LAUNCH STOPPED: no worktree at {absolute}\n", True
    command = join((
        "claude",
        "-p",
        "--settings",
        str(write_settings(role, absolute)),
    ))
    location = str(absolute_path(brief))
    brief_path = quote(location)
    return (
        f"cd {quote(str(absolute))} && {command} < {brief_path}\n",
        False,
    )
