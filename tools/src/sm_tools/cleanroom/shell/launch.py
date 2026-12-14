from collections.abc import Sequence
from pathlib import Path
from shlex import join, quote
from typing import Final, TypedDict, assert_never, final

from msgspec.json import encode
from std.collections import FrozenList
from std.decode import closed_record
from std.record import record

from sm_tools.cleanroom.core.confine import Role, deny_rules
from sm_tools.lane.shell.worktree import add_lane
from sm_tools.shell.decoding import decoded, toml_bytes

CONFINED: Final = Path("tools/cleanroom/confined.toml")
TOOLCHAIN: Final = FrozenList(("~/.cargo", "~/.rustup"))


@final
@closed_record
@record
class RoleDenial:
    deny: Sequence[str]


@final
@closed_record
@record
class Confined:
    shared: Sequence[str]
    commands: Sequence[str]
    implementer: RoleDenial
    reviewer: RoleDenial


Permissions: Final = TypedDict(
    "Permissions",
    {
        "deny": Sequence[str],
        "defaultMode": str,
        "blockReadsOutsideWorkingDirectories": bool,
        "blockWritesOutsideWorkingDirectories": bool,
    },
    closed=True,
)

Filesystem: Final = TypedDict(
    "Filesystem",
    {"allowRead": Sequence[str]},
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
    return encode(
        Settings(
            permissions=Permissions(
                deny=rules,
                defaultMode="acceptEdits",
                blockReadsOutsideWorkingDirectories=True,
                blockWritesOutsideWorkingDirectories=True,
            ),
            sandbox=Sandbox(
                filesystem=Filesystem(allowRead=TOOLCHAIN),
                enabled=True,
                failIfUnavailable=True,
                allowUnsandboxedCommands=False,
                autoAllowBashIfSandboxed=True,
            ),
        ),
    )


def settings_path(worktree: Path) -> Path:
    return worktree.with_name(f"{worktree.name}.settings.json")


def write_settings(role: Role, worktree: Path) -> Path:
    text = CONFINED.read_bytes()
    confined = decoded(toml_bytes(text, schema=Confined), str(CONFINED))
    written = settings_path(worktree)
    _ = written.write_bytes(settings(confined, role, worktree=worktree))
    return written


def launch(
    role: Role, branch: str, *, worktree: Path, base: str, brief: Path
) -> tuple[str, bool]:
    absolute = worktree.absolute()
    if add_lane(branch, path=absolute, base=base, issues=()):
        return f"LAUNCH STOPPED: no worktree at {absolute}\n", True
    command = join((
        "claude",
        "-p",
        "--settings",
        str(write_settings(role, absolute)),
    ))
    brief_path = quote(str(brief.absolute()))
    return (
        f"cd {quote(str(absolute))} && {command} < {brief_path}\n",
        False,
    )
