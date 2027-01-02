from typing import Final
lazy from pathlib import Path

from std.collections import FrozenOrderedDict, OrderedMapping, OrderedSequence

from sm_tools.shell.application.io import is_file, read_text
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.changes import RUST

LISTED: Final = (
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
    "--",
)


def rust_sources(
    root: Path,
    folders: OrderedSequence[str],
) -> OrderedMapping[str, str]:
    patterns = (f"{folder.rstrip('/')}/*{RUST}" for folder in folders)
    listed = output("git", *LISTED, *patterns, cwd=root, check=True)
    return FrozenOrderedDict.of_pairs(
        (path, read_text(root / path))
        for path in sorted(listed.stdout.decode().split("\0"))
        if path and is_file(root / path)
    )
