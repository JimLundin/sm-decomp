from pathlib import Path
from shlex import join, quote
from typing import Final, final
lazy from collections.abc import Sequence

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


@final
@record
class Permissions:
    deny: Sequence[str]
    defaultMode: str = "acceptEdits"
    blockReadsOutsideWorkingDirectories: bool = True
    blockWritesOutsideWorkingDirectories: bool = True


@final
@record
class Filesystem:
    allowRead: Sequence[str]


@final
@record
class Sandbox:
    filesystem: Filesystem
    enabled: bool = True
    failIfUnavailable: bool = True
    allowUnsandboxedCommands: bool = False
    autoAllowBashIfSandboxed: bool = True


@final
@record
class Settings:
    permissions: Permissions
    sandbox: Sandbox


def denied(confined: Confined, role: Role) -> FrozenList[str]:
    own = confined.implementer if role is Role.IMPLEMENTER else confined.reviewer
    return FrozenList((*confined.shared, *own.deny))


def settings(confined: Confined, role: Role, *, worktree: Path) -> bytes:
    rules = deny_rules(
        str(worktree), denied(confined, role), commands=confined.commands
    )
    return encode(
        Settings(
            permissions=Permissions(deny=rules),
            sandbox=Sandbox(filesystem=Filesystem(allowRead=TOOLCHAIN)),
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
    command = join(
        (
            "claude",
            "-p",
            "--settings",
            str(write_settings(role, absolute)),
        )
    )
    brief_path = quote(str(brief.absolute()))
    return (
        f"cd {quote(str(absolute))} && {command} < {brief_path}\n",
        False,
    )
