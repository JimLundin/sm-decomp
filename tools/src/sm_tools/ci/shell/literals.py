lazy from pathlib import Path

import msgspec

from sm_tools.ci.core import literals
from sm_tools.ci.shell.game_source import (
    added,
    command,
    files_at,
    printed,
    working_files,
)


def check(root: Path, *, commit: str) -> int:
    ledger = msgspec.toml.decode(
        (root / literals.LEDGER).read_bytes(),
        type=dict[str, dict[str, dict[str, int]]],
        strict=True,
    )
    return printed(
        literals.findings(
            literals.sightings(working_files(root)),
            added=added(root, commit=commit),
            listed=literals.flat(ledger),
            at_base=literals.counts(
                literals.sightings(files_at(root, commit=commit))
            ),
        )
    )


def write(root: Path) -> int:
    found = literals.counts(literals.sightings(working_files(root)))
    _ = (root / literals.LEDGER).write_text(
        literals.written(found), encoding="utf-8"
    )
    return 0


def main() -> int:
    return command(literals.USAGE, check=check, write=write)
