import sys
lazy from pathlib import Path

import msgspec
from ordered.types import FrozenOrderedDict

from sm_tools.ci.core import design as core
from sm_tools.ci.shell.game_source import command, printed
from sm_tools.shell.changes import file_at
from sm_tools.shell.sources import rust_sources


def parsed(text: str) -> FrozenOrderedDict[str, FrozenOrderedDict[str, int]]:
    tables = msgspec.toml.decode(
        text, type=dict[str, dict[str, int]], strict=True
    )
    return FrozenOrderedDict(
        (measure, FrozenOrderedDict(counts))
        for measure, counts in tables.items()
    )


def found(root: Path) -> FrozenOrderedDict[str, core.Counts]:
    return core.found(rust_sources(root, core.SCANNED))


def check(root: Path, commit: str) -> int:
    now = found(root)
    landed = file_at(root, commit, core.LEDGER)
    status = printed(
        core.findings(
            now,
            parsed((root / core.LEDGER).read_text(encoding="utf-8")),
            parsed(landed) if landed is not None else None,
        )
    )
    _ = sys.stderr.write(core.summary(now))
    return status


def write(root: Path) -> int:
    now = found(root)
    _ = (root / core.LEDGER).write_text(core.written(now), encoding="utf-8")
    _ = sys.stderr.write(core.summary(now))
    return 0


def main() -> int:
    return command(core.USAGE, check, write)
