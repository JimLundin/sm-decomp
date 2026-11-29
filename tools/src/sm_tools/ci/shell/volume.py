import csv
import io
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
lazy from collections.abc import Sequence

from ordered import FrozenOrderedDict

from sm_tools.ci.core.volume import (
    BINARY,
    SCC,
    USAGE,
    WORKSPACE,
    counted,
    crates,
    report,
)
from sm_tools.shell.process import git

type Counts = FrozenOrderedDict[str, int]


def output(command: Sequence[str], root: Path) -> str:
    return subprocess.run(
        command, cwd=root, capture_output=True, text=True, check=True
    ).stdout


def counts(root: Path, scc: str) -> tuple[Counts, Counts]:
    binary = crates(output(BINARY, root), str(root))
    every = crates(output(WORKSPACE, root), str(root))
    outside = [name for name in every if name not in binary]
    table = output((scc, *SCC, *(f"{name}/src" for name in every)), root)
    files = tuple(
        (row.get("Provider", ""), int(row.get("Code") or 0))
        for row in csv.DictReader(io.StringIO(table))
    )
    lines = counted(files, every)
    return (
        FrozenOrderedDict((name, lines[name]) for name in binary),
        FrozenOrderedDict((name, lines[name]) for name in outside),
    )


def at(revision: str, root: Path, scc: str) -> tuple[Counts, Counts]:
    with tempfile.TemporaryDirectory(prefix="volume.") as place:
        checkout = Path(place) / "tree"
        added = git(
            "worktree",
            "add",
            "-q",
            "--detach",
            str(checkout),
            revision,
            cwd=root,
        )
        if added.returncode:
            raise SystemExit(added.stderr.strip())
        try:
            return counts(checkout, scc)
        finally:
            _ = git("worktree", "remove", "--force", str(checkout), cwd=root)


def main() -> int:
    arguments = sys.argv[1:]
    scc = shutil.which("scc")
    if len(arguments) > 1 or scc is None:
        print(
            USAGE
            if scc
            else "volume: no scc on PATH; install the standards' SCC pin",
            file=sys.stderr,
        )
        return 2
    root = Path(git("rev-parse", "--show-toplevel").stdout.strip())
    binary, outside = counts(root, scc)
    before = (arguments[0], *at(arguments[0], root, scc)) if arguments else None
    print(report(binary, outside, before), end="")
    return 0
