lazy from pathlib import Path

import msgspec

from sm_tools.ci.core import literals as core
from sm_tools.ci.shell.game_source import (
    added,
    command,
    files_at,
    printed,
    working_files,
)


def check(root: Path, commit: str) -> int:
    try:
        ledger = msgspec.toml.decode(
            (root / core.LEDGER).read_bytes(),
            type=dict[str, dict[str, dict[str, int]]],
            strict=True,
        )
    except msgspec.DecodeError as error:
        message = f"{core.LEDGER}: {error}"
        raise SystemExit(message) from error
    return printed(
        core.findings(
            core.sightings(working_files(root)),
            added(root, commit),
            core.flat(ledger),
            core.counts(core.sightings(files_at(root, commit))),
        )
    )


def write(root: Path) -> int:
    found = core.counts(core.sightings(working_files(root)))
    _ = (root / core.LEDGER).write_text(core.written(found), encoding="utf-8")
    return 0


def main() -> int:
    return command(core.USAGE, check, write)
