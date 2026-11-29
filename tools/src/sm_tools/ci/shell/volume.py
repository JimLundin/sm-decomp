import csv
import io
import shutil
import sys
import tempfile
from pathlib import Path
lazy from collections.abc import Sequence

from ordered import FrozenOrderedDict

from sm_tools.ci.core.volume import (
    BINARY,
    SCC,
    USAGE,
    WORKTREE,
    counted,
    crates,
    no_app,
    pinned,
    report,
    wrong_scc,
)
from sm_tools.lane.shell.worktree import standards
from sm_tools.shell.process import git, run

type Counts = FrozenOrderedDict[str, int]


def output(command: Sequence[str], root: Path) -> str:
    done = run(command, cwd=root)
    if done.status:
        message = f"volume: {' '.join(command)} in {root}: {done.output()}"
        raise SystemExit(message)
    return done.output()


def counts(checkout: Path, scc: str) -> Counts:
    root = checkout.resolve()
    binary = crates(output(BINARY, root), str(root))
    if refused := no_app(binary, str(root)):
        raise SystemExit(refused)
    table = output((scc, *SCC, *(f"{name}/src" for name in binary)), root)
    files = tuple(
        (row.get("Provider", ""), int(row.get("Code") or 0))
        for row in csv.DictReader(io.StringIO(table))
    )
    return counted(files, binary)


def at(revision: str, root: Path, scc: str) -> Counts:
    with tempfile.TemporaryDirectory(prefix="volume.") as place:
        checkout = Path(place) / "tree"
        _ = output((*WORKTREE, str(checkout), revision), root)
        try:
            return counts(checkout, scc)
        finally:
            _ = git("worktree", "remove", "--force", str(checkout), cwd=root)


def pinned_scc(root: Path) -> str:
    place = standards(root)
    if place is None:
        raise SystemExit(1)
    pin = pinned((place / "tools.env").read_text(encoding="utf-8"))
    scc = shutil.which("scc")
    version = "" if scc is None else output((scc, "--version"), root)
    if refused := wrong_scc(version, pin):
        raise SystemExit(refused)
    return str(scc)


def main() -> int:
    arguments = sys.argv[1:]
    if len(arguments) > 1:
        print(USAGE, file=sys.stderr)
        return 2
    root = Path(git("rev-parse", "--show-toplevel").stdout.strip())
    scc = pinned_scc(root)
    before = (arguments[0], at(arguments[0], root, scc)) if arguments else None
    print(report(counts(root, scc), before), end="")
    return 0
