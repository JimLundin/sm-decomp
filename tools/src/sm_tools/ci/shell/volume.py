import sys
import tempfile
from pathlib import Path

from checks.core.cargo import closure
from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from checks.core.cargo import CargoMetadata

from sm_tools.ci.core.volume import (
    USAGE,
    WORKTREE,
    counted,
    crates,
    no_app,
    report,
)
from sm_tools.repository.shell.inventory import (
    graph,
    inventory,
    output,
    pinned_scc,
    worktree_paths,
)
from sm_tools.shell.process import git

type Counts = FrozenOrderedDict[str, int]
EDGES = FrozenOrderedSet(("normal", "build"))


def binary(metadata: CargoMetadata) -> FrozenList[str]:
    return crates(
        FrozenList(
            package.path
            for package in closure(metadata, FrozenOrderedSet(("app",)), EDGES)
        )
    )


def counts(checkout: Path, scc: str, revision: str | None = None) -> Counts:
    root = checkout.resolve()
    found = binary(graph(root))
    if refused := no_app(found, str(root)):
        raise SystemExit(refused)
    repository = inventory(root, scc, worktree_paths(root), revision)
    return counted(repository["files"], found)


def at(revision: str, root: Path, scc: str) -> Counts:
    commit = output(
        (
            "git",
            "rev-parse",
            "--verify",
            "--end-of-options",
            f"{revision}^{{commit}}",
        ),
        root,
    ).strip()
    with tempfile.TemporaryDirectory(prefix="volume.") as place:
        checkout = Path(place) / "tree"
        _ = output((*WORKTREE, str(checkout), commit), root)
        try:
            return counts(checkout, scc, commit)
        finally:
            _ = git("worktree", "remove", "--force", str(checkout), cwd=root)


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
