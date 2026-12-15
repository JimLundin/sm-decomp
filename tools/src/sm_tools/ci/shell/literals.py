lazy from pathlib import Path

from sm_tools.ci.core import literals
from sm_tools.ci.shell.game_source import (
    added,
    command,
    files_at,
    printed,
    working_files,
)
from sm_tools.shell.decoding import decoded, toml_bytes


def check(root: Path, commit: str) -> int:
    text = (root / literals.LEDGER).read_bytes()
    found = toml_bytes(text, schema=dict[str, dict[str, dict[str, int]]])
    ledger = decoded(found, literals.LEDGER, refusal=SystemExit)
    return printed(
        literals.findings(
            literals.sightings(working_files(root)),
            added(root, commit),
            listed=literals.flat(ledger),
            at_base=literals.counts(literals.sightings(files_at(root, commit))),
        )
    )


def write(root: Path) -> int:
    found = literals.counts(literals.sightings(working_files(root)))
    _ = (root / literals.LEDGER).write_text(
        literals.written(found), encoding="utf-8"
    )
    return 0


def main() -> int:
    return command(literals.USAGE, check, write=write)
