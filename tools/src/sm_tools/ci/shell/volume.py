import sys
from pathlib import Path
from typing import Final

from std.collections import FrozenList, FrozenOrderedSet
lazy from std.collections import OrderedMapping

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
from sm_tools.shell.git import git
from sm_tools.shell.io import perform_io, temporary_directory
from sm_tools.shell.process import output
lazy from sm_tools.repository.core.cargo_graph import Graph

type Counts = OrderedMapping[str, int]
EDGES: Final = FrozenOrderedSet[str](("normal", "build"))


def binary(graph: Graph) -> FrozenList[str]:
    return crates(
        FrozenList(
            package.path
            for package in closure(
                graph, names=FrozenOrderedSet(("app",)), kinds=EDGES
            )
        )
    )


def counts(checkout: Path, scc: str, *, revision: str | None = None) -> Counts:
    root = perform_io(checkout.resolve)
    found = binary(graph(root))
    if refused := no_app(found, root=str(root)):
        raise SystemExit(refused)
    repository = inventory(
        root, scc=scc, paths=worktree_paths(root), revision=revision
    )
    return counted(repository.files, directories=found)


def at(revision: str, root: Path, *, scc: str) -> Counts:
    resolved = output(
        "git",
        "rev-parse",
        "--verify",
        "--end-of-options",
        f"{revision}^{{commit}}",
        cwd=root,
    )
    commit = command_text(resolved, "git", root=root).strip()
    with temporary_directory(prefix="volume.") as place:
        checkout = Path(place) / "tree"
        added = output(*WORKTREE, str(checkout), commit, cwd=root)
        _ = command_text(added, "git", root=root)
        try:
            return counts(checkout, scc, revision=commit)
        finally:
            _ = git(str(root), "worktree", "remove", "--force", str(checkout))


def main() -> int:
    match sys.argv[1:]:
        case []:
            earlier = None
        case [revision]:
            earlier = revision
        case _:
            _ = sys.stderr.write(f"{USAGE}\n")
            return 2
    root = Path(git(".", "rev-parse", "--show-toplevel").stdout.strip())
    scc = pinned_scc(root)
    before = (
        (earlier, at(earlier, root, scc=scc)) if earlier is not None else None
    )
    _ = sys.stdout.write(report(counts(root, scc), before=before))
    return 0
