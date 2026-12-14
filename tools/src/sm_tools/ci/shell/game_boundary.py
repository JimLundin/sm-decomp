import sys
lazy from pathlib import Path

import msgspec
from ordered.types import FrozenOrderedDict
lazy from ordered.types import FrozenList

from sm_tools.ci.core import game_boundary as core
from sm_tools.ci.shell.game_source import added, command, printed, working_files
from sm_tools.shell.changes import file_at


class Module(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    decisions: int


def parsed(
    text: str | bytes, *, source: str = core.LEDGER
) -> FrozenOrderedDict[str, int]:
    try:
        modules = msgspec.toml.decode(text, type=dict[str, Module], strict=True)
    except msgspec.DecodeError as error:
        message = f"{source}: {error}"
        raise SystemExit(message) from error
    return FrozenOrderedDict((p, m.decisions) for p, m in modules.items())


def found(root: Path) -> FrozenOrderedDict[str, FrozenList[int]]:
    return FrozenOrderedDict(
        (path, core.decisions(text))
        for path, text in working_files(root).items()
        if core.scanned(path)
    )


def check(root: Path, commit: str) -> int:
    modules = found(root)
    landed = file_at(root, commit, core.LEDGER)
    status = printed(
        core.findings(
            modules,
            added(root, commit),
            parsed((root / core.LEDGER).read_bytes()),
            parsed(landed, source=f"{commit}:{core.LEDGER}")
            if landed is not None
            else None,
        )
    )
    _ = sys.stderr.write(core.summary(modules))
    return status


def write(root: Path) -> int:
    modules = found(root)
    _ = (root / core.LEDGER).write_text(core.written(modules), encoding="utf-8")
    _ = sys.stderr.write(core.summary(modules))
    return 0


def main() -> int:
    return command(core.USAGE, check, write)
