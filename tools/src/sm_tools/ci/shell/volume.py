import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Final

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
    output,
    pinned_scc,
    worktree_paths,
)
from sm_tools.shell.process import git
lazy from sm_tools.repository.core.cargo_graph import Graph

type Counts = FrozenOrderedDict[str, int]
EDGES: Final = FrozenOrderedSet(("normal", "build"))


def binary(graph: Graph) -> FrozenList[str]:
    return crates(
        FrozenList(
            package.path
            for package in closure(
                graph, names=FrozenOrderedSet(("app",)), kinds=EDGES
            )
        )
    )


def counts(checkout: Path, *, scc: str, revision: str | None = None) -> Counts:
    root = checkout.resolve()
    found = binary(graph(root))
    if refused := no_app(found, root=str(root)):
        raise SystemExit(refused)
    match inventory(
        root, scc=scc, paths=worktree_paths(root), revision=revision
    ):
        case {"files": files}:
            return counted(files, directories=found)
        case repository:
            raise KeyError(repository)


def at(revision: str, *, root: Path, scc: str) -> Counts:
    commit = output(
        (
            "git",
            "rev-parse",
            "--verify",
            "--end-of-options",
            f"{revision}^{{commit}}",
        ),
        root=root,
    ).strip()
    with TemporaryDirectory(prefix="volume.") as place:
        checkout = Path(place) / "tree"
        _ = output((*WORKTREE, str(checkout), commit), root=root)
        try:
            return counts(checkout, scc=scc, revision=commit)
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
    before = (
        (earlier, at(earlier, root=root, scc=scc))
        if earlier is not None
        else None
    )
    print(report(counts(root, scc=scc), before=before), end="")
    return 0
