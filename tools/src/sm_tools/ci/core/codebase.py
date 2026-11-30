import json
from pathlib import PurePosixPath
from typing import NamedTuple
lazy from collections.abc import Sequence


class FileLines(NamedTuple):
    path: str
    language: str
    lines: int
    code: int
    comments: int
    blanks: int


type Tree = dict[str, Tree | tuple[str, int, int, int, int]]


def embedded_tree(files: Sequence[FileLines], revision: str) -> str:
    root: Tree = {}
    for file in files:
        parts = PurePosixPath(file.path).parts
        directory = root
        for part in parts[:-1]:
            child = directory.setdefault(part, {})
            if not isinstance(child, dict):
                msg = f"file used as a directory in the report: {file.path}"
                raise TypeError(msg)
            directory = child
        directory[parts[-1]] = file[1:]
    return json.dumps(
        {
            "revision": revision,
            "fileFields": FileLines._fields[1:],
            "tree": root,
        },
        separators=(",", ":"),
        sort_keys=True,
    ).replace("<", "\\u003c")
