from typing import Final
lazy from collections.abc import Sequence
lazy from pathlib import Path

from std.collections import FrozenOrderedDict

from sm_tools.shell.changes import RUST
from sm_tools.shell.process import output

LISTED: Final = (
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
    "--",
)


def rust_sources(
    root: Path, folders: Sequence[str]
) -> FrozenOrderedDict[str, str]:
    patterns = (f"{folder.rstrip('/')}/*{RUST}" for folder in folders)
    listed = output("git", *LISTED, *patterns, cwd=str(root), check=True)
    return FrozenOrderedDict(
        (path, (root / path).read_text(encoding="utf-8"))
        for path in sorted(listed.stdout.decode().split("\0"))
        if path and (root / path).is_file()
    )
