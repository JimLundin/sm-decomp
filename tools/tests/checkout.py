lazy from pathlib import Path

from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.process import output


def indexed_checkout(folder: Path) -> Path:
    if (ROOT / ".git").exists():
        return ROOT
    _ = output("git", "init", "-q", str(folder), check=True)
    _ = output(
        "git",
        f"--git-dir={folder / '.git'}",
        "add",
        "--all",
        cwd=ROOT,
        check=True,
    )
    _ = output("git", "checkout-index", "--all", cwd=folder, check=True)
    return folder
