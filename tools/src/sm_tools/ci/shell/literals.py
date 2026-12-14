lazy from pathlib import Path

from sm_tools.ci.core import literals as core
from sm_tools.ci.shell.game_source import (
    added,
    command,
    files_at,
    printed,
    working_files,
)
from sm_tools.shell.decoding import decoded, toml_bytes


def check(root: Path, commit: str) -> int:
    text = (root / core.LEDGER).read_bytes()
    found = toml_bytes(text, schema=dict[str, dict[str, dict[str, int]]])
    ledger = decoded(found, core.LEDGER, refusal=SystemExit)
    return printed(
        core.findings(
            core.sightings(working_files(root)),
            added(root, commit),
            listed=core.flat(ledger),
            at_base=core.counts(core.sightings(files_at(root, commit))),
        )
    )


def write(root: Path) -> int:
    found = core.counts(core.sightings(working_files(root)))
    _ = (root / core.LEDGER).write_text(core.written(found), encoding="utf-8")
    return 0


def main() -> int:
    return command(core.USAGE, check, write=write)
