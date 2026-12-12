lazy from pathlib import Path

from std.decode import decoded_toml

from sm_tools.ci.core import literals as core
from sm_tools.ci.shell.game_source import (
    added,
    command,
    files_at,
    printed,
    working_files,
)
from sm_tools.shell.decoding import decoded


def check(root: Path, commit: str) -> int:
    text = (root / core.LEDGER).read_text(encoding="utf-8")
    found = decoded_toml(text, schema=dict[str, dict[str, dict[str, int]]])
    ledger = decoded(found, core.LEDGER)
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
