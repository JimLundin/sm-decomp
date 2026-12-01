import sys
import tempfile
from pathlib import Path

from ordered import FrozenOrderedDict

from sm_tools.ci.core.volume import (
    BINARY,
    USAGE,
    WORKTREE,
    counted,
    crates,
    no_app,
    report,
)
from sm_tools.repository.shell.inventory import (
    inventory,
    output,
    pinned_scc,
    worktree_paths,
)
from sm_tools.shell.process import git

type Counts = FrozenOrderedDict[str, int]


def counts(checkout: Path, scc: str, revision: str | None = None) -> Counts:
    root = checkout.resolve()
    binary = crates(output(BINARY, root), str(root))
    if refused := no_app(binary, str(root)):
        raise SystemExit(refused)
    repository = inventory(root, scc, worktree_paths(root), revision)
    return counted(repository["files"], binary)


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
