import sys
import tempfile
from pathlib import Path

from checks.runtime.git import git
from checks.runtime.process import output
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.ci.core.volume import (
    USAGE,
    WORKTREE,
    counted,
    crates,
    no_app,
    report,
)
from sm_tools.repository.core.cargo_graph import closure
from sm_tools.repository.shell.inventory import (
    graph,
    inventory,
    pinned_scc,
    worktree_paths,
)
from sm_tools.shell.decoding import command_text
lazy from sm_tools.repository.core.cargo_graph import Graph

type Counts = FrozenOrderedDict[str, int]
EDGES: FrozenOrderedSet[str] = FrozenOrderedSet(("normal", "build"))


def binary(graph: Graph) -> FrozenList[str]:
    return crates(
        FrozenList(
            package.path
            for package in closure(graph, FrozenOrderedSet(("app",)), EDGES)
        )
    )


def counts(checkout: Path, scc: str, revision: str | None = None) -> Counts:
    root = checkout.resolve()
    found = binary(graph(root))
    if refused := no_app(found, str(root)):
        raise SystemExit(refused)
    match inventory(root, scc, worktree_paths(root), revision):
        case {"files": files}:
            return counted(files, found)
        case repository:
            raise KeyError(repository)


def at(revision: str, root: Path, scc: str) -> Counts:
    resolved = output(
        "git",
        "rev-parse",
        "--verify",
        "--end-of-options",
        f"{revision}^{{commit}}",
        cwd=root,
    )
    commit = command_text(resolved, "git", root).strip()
    with tempfile.TemporaryDirectory(prefix="volume.") as place:
        checkout = Path(place) / "tree"
        added = output(*WORKTREE, str(checkout), commit, cwd=root)
        _ = command_text(added, "git", root)
        try:
            return counts(checkout, scc, commit)
        finally:
            _ = git(str(root), "worktree", "remove", "--force", str(checkout))


def main() -> int:
    match sys.argv[1:]:
        case []:
            earlier = None
        case [revision]:
            earlier = revision
        case _:
            print(USAGE, file=sys.stderr)
            return 2
    root = Path(git(".", "rev-parse", "--show-toplevel").stdout.strip())
    scc = pinned_scc(root)
    before = (earlier, at(earlier, root, scc)) if earlier is not None else None
    print(report(counts(root, scc), before), end="")
    return 0
