import json
import shlex
from pathlib import Path
lazy from collections.abc import Sequence

from std.collections import FrozenList
from std.decode import closed_record
from std.record import record

from sm_tools.cleanroom.core.confine import Role, deny_rules
from sm_tools.lane.shell.worktree import add_lane
from sm_tools.shell.decoding import decoded, toml_bytes

CONFINED = Path("tools/cleanroom/confined.toml")
TOOLCHAIN = ("~/.cargo", "~/.rustup")


@closed_record
@record
class RoleDenial:
    deny: Sequence[str]


@closed_record
@record
class Confined:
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
    return json.dumps(
        {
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
        },
        ensure_ascii=False,
        separators=(",", ":"),
    ).encode()


def settings_path(worktree: Path) -> Path:
    return worktree.with_name(f"{worktree.name}.settings.json")


def write_settings(role: Role, worktree: Path) -> Path:
    text = CONFINED.read_bytes()
    confined = decoded(toml_bytes(text, schema=Confined), str(CONFINED))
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
