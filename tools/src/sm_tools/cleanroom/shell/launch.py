import shlex
from pathlib import Path
lazy from collections.abc import Sequence

import msgspec
from std.collections import FrozenList

from sm_tools.cleanroom.core.confine import Role, deny_rules
from sm_tools.lane.shell.worktree import add_lane

CONFINED = Path("tools/cleanroom/confined.toml")
TOOLCHAIN = ("~/.cargo", "~/.rustup")


class RoleDenial(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    deny: Sequence[str]


class Confined(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    shared: Sequence[str]
    commands: Sequence[str]
    implementer: RoleDenial
    reviewer: RoleDenial


def denied(confined: Confined, role: Role) -> FrozenList[str]:
    match role:
        case Role.IMPLEMENTER:
            own = confined.implementer
        case Role.REVIEWER:
            own = confined.reviewer
    return FrozenList((*confined.shared, *own.deny))


def settings(confined: Confined, role: Role, worktree: Path) -> bytes:
    rules = deny_rules(str(worktree), denied(confined, role), confined.commands)
    return msgspec.json.encode({
        "permissions": {
            "deny": list(rules),
            "defaultMode": "acceptEdits",
            "blockReadsOutsideWorkingDirectories": True,
            "blockWritesOutsideWorkingDirectories": True,
        },
        "sandbox": {
            "enabled": True,
            "failIfUnavailable": True,
            "allowUnsandboxedCommands": False,
            "autoAllowBashIfSandboxed": True,
            "filesystem": {"allowRead": list(TOOLCHAIN)},
        },
    })


def settings_path(worktree: Path) -> Path:
    return worktree.with_name(f"{worktree.name}.settings.json")


def write_settings(role: Role, worktree: Path) -> Path:
    confined = msgspec.toml.decode(CONFINED.read_bytes(), type=Confined)
    written = settings_path(worktree)
    _ = written.write_bytes(settings(confined, role, worktree))
    return written


def launch(
    role: Role, branch: str, worktree: Path, base: str, brief: Path
) -> tuple[str, bool]:
    worktree = worktree.absolute()
    if add_lane(branch, worktree, base, ()):
        return f"LAUNCH STOPPED: no worktree at {worktree}\n", True
    command = shlex.join((
        "claude",
        "-p",
        "--settings",
        str(write_settings(role, worktree)),
    ))
    brief_path = shlex.quote(str(brief.absolute()))
    return (
        f"cd {shlex.quote(str(worktree))} && {command} < {brief_path}\n",
        False,
    )
