import csv
import io
import shutil
import sys
import tempfile
from pathlib import Path
lazy from collections.abc import Sequence

from ordered import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.codebase import FileLines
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


def scc_files(
    scc: str, root: Path, options: Sequence[str]
) -> FrozenList[FileLines]:
    table = output(
        (scc, "--no-cocomo", "--by-file", "--format", "csv", *options), root
    )
    return FrozenList(
        FileLines(
            row["Provider"],
            "Other text" if row["Language"] == "Unknown" else row["Language"],
            int(row["Lines"]),
            int(row["Code"]),
            int(row["Comments"]),
            int(row["Blanks"]),
        )
        for row in csv.DictReader(io.StringIO(table))
    )


def counts(checkout: Path, scc: str) -> Counts:
    root = checkout.resolve()
    binary = crates(output(BINARY, root), str(root))
    if refused := no_app(binary, str(root)):
        raise SystemExit(refused)
    files = scc_files(scc, root, (*SCC, *(f"{name}/src" for name in binary)))
    return counted(tuple((f.path, f.code) for f in files), binary)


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
