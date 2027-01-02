import sys
from typing import final
lazy from pathlib import Path

from std.collections import FrozenOrderedDict
from std.record import record
lazy from std.collections import OrderedMapping

from sm_tools.core.ci import game_boundary
from sm_tools.shell.application.decoding import decoded, toml_bytes
from sm_tools.shell.application.io import read_bytes, write_text
from sm_tools.shell.interfaces.changes import file_at
from sm_tools.shell.interfaces.ci.game_source import (
    added,
    command,
    printed,
    working_files,
)


@final
@record
class Module:
    decisions: int


def parsed(
    text: str | bytes,
    *,
    source: str = game_boundary.LEDGER,
) -> OrderedMapping[str, int]:
    found = toml_bytes(text, schema=dict[str, Module])
    modules = decoded(found, source, refusal=SystemExit)
    return FrozenOrderedDict.of_pairs(
        (p, m.decisions) for p, m in modules.items()
    )


def found(root: Path) -> game_boundary.Found:
    return FrozenOrderedDict.of_pairs(
        (path, game_boundary.decisions(text))
        for path, text in working_files(root).items()
        if game_boundary.scanned(path)
    )


def check(root: Path, commit: str) -> int:
    modules = found(root)
    landed = file_at(root, commit, git_name=game_boundary.LEDGER)
    ledger = read_bytes(root / game_boundary.LEDGER)
    findings = game_boundary.findings(
        modules,
        added=added(root, commit),
        ledger=parsed(ledger),
        at_base=parsed(landed, source=f"{commit}:{game_boundary.LEDGER}")
        if landed is not None
        else None,
    )
    status = printed(findings)
    _ = sys.stderr.write(game_boundary.summary(modules))
    return status


def write(root: Path) -> int:
    modules = found(root)
    write_text(root / game_boundary.LEDGER, game_boundary.written(modules))
    _ = sys.stderr.write(game_boundary.summary(modules))
    return 0


def main() -> int:
    return command(game_boundary.USAGE, check, write=write)
