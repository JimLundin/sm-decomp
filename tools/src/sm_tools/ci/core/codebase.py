import json
from pathlib import PurePosixPath

lazy from sm_tools.repository.files import Repository

COUNT_FIELDS = ("lines", "code", "comments", "blanks")

type Tree = dict[str, Tree | tuple[str | None, int, int, int, int]]


def placed(
    root: Tree, path: str, entry: tuple[str | None, int, int, int, int]
) -> None:
    *folders, name = PurePosixPath(path).parts
    directory = root
    for part in folders:
        child = directory.setdefault(part, {})
        if not isinstance(child, dict):
            msg = f"file used as a directory in the report: {path}"
            raise TypeError(msg)
        directory = child
    directory |= {name: entry}


def embedded_tree(repository: Repository) -> str:
    match repository:
        case {"revision": revision, "files": files}:
            pass
        case _:
            raise KeyError(repository)
    root: Tree = {}
    for file in files.values():
        match file:
            case {"counts": None}:
                pass
            case {
                "path": path,
                "language": language,
                "counts": {
                    "lines": lines,
                    "code": code,
                    "comments": comments,
                    "blanks": blanks,
                },
            }:
                placed(root, path, (language, lines, code, comments, blanks))
            case _:
                raise KeyError(file)
    return json.dumps(
        {
            "revision": revision,
            "fileFields": ("language", *COUNT_FIELDS),
            "tree": root,
        },
        separators=(",", ":"),
        sort_keys=True,
    ).replace("<", "\\u003c")
