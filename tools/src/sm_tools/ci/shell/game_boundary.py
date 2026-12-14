import sys
from typing import final
lazy from pathlib import Path

from std.collections import FrozenOrderedDict
from std.decode import closed_record
from std.record import record
lazy from std.collections import FrozenList

from sm_tools.ci.core import game_boundary as core
from sm_tools.ci.shell.game_source import added, command, printed, working_files
from sm_tools.shell.changes import file_at
from sm_tools.shell.decoding import decoded, toml_bytes


@final
@closed_record
@record
class Module:
    decisions: int


def parsed(
    text: str | bytes, *, source: str = core.LEDGER
) -> FrozenOrderedDict[str, int]:
    found = toml_bytes(text, schema=dict[str, Module])
    modules = decoded(found, source, refusal=SystemExit)
    return FrozenOrderedDict((p, m.decisions) for p, m in modules.items())


def found(root: Path) -> FrozenOrderedDict[str, FrozenList[int]]:
    return FrozenOrderedDict(
        (path, core.decisions(text))
        for path, text in working_files(root).items()
        if core.scanned(path)
    )


def check(root: Path, commit: str) -> int:
    modules = found(root)
    landed = file_at(root, commit, path=core.LEDGER)
    status = printed(
        core.findings(
            modules,
            added=added(root, commit),
            ledger=parsed((root / core.LEDGER).read_bytes()),
            at_base=parsed(landed, source=f"{commit}:{core.LEDGER}")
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
    return command(core.USAGE, check, write=write)
