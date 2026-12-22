lazy from pathlib import Path

from sm_tools.core.ci import literals
from sm_tools.shell.application.decoding import decoded, toml_bytes
from sm_tools.shell.application.io import read_bytes, write_text
from sm_tools.shell.interfaces.ci.game_source import (
    added,
    command,
    files_at,
    printed,
    working_files,
)


def check(root: Path, commit: str) -> int:
    text = read_bytes(root / literals.LEDGER)
    found = toml_bytes(text, schema=literals.Ledger)
    ledger = decoded(found, literals.LEDGER, refusal=SystemExit)
    working = working_files(root)
    previous = files_at(root, commit)
    base = literals.sightings(previous)
    findings = literals.findings(
        literals.sightings(working),
        added(root, commit),
        listed=literals.flat(ledger),
        at_base=literals.counts(base),
    )
    return printed(findings)


def write(root: Path) -> int:
    working = working_files(root)
    found = literals.counts(literals.sightings(working))
    write_text(root / literals.LEDGER, literals.written(found))
    return 0


def main() -> int:
    return command(literals.USAGE, check, write=write)
