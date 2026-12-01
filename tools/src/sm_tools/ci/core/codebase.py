import json
from pathlib import PurePosixPath

lazy from sm_tools.repository.files import Repository

COUNT_FIELDS = ("lines", "code", "comments", "blanks")

type Tree = dict[str, Tree | tuple[str | None, int, int, int, int]]


def embedded_tree(repository: Repository) -> str:
    root: Tree = {}
    for file in repository["files"].values():
        counts = file["counts"]
        if counts is None:
            continue
        parts = PurePosixPath(file["path"]).parts
        directory = root
        for part in parts[:-1]:
            child = directory.setdefault(part, {})
            if not isinstance(child, dict):
                msg = f"file used as a directory in the report: {file['path']}"
                raise TypeError(msg)
            directory = child
        lines, code, comments, blanks = (
            counts[field] for field in COUNT_FIELDS
        )
        directory[parts[-1]] = file["language"], lines, code, comments, blanks
    return json.dumps(
        {
            "revision": repository["revision"],
            "fileFields": ("language", *COUNT_FIELDS),
            "tree": root,
        },
        separators=(",", ":"),
        sort_keys=True,
    ).replace("<", "\\u003c")
