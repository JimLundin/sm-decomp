import json
from pathlib import PurePosixPath
lazy from collections.abc import Sequence

lazy from sm_tools.repository.files import Repository
lazy from sm_tools.repository.progress import Owned, Tagged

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


ISSUES = "https://github.com/JimLundin/sm-decomp/issues"

ADMITTED_HEADING = (
    "### What the played runs take from the records\n\n"
    "Each input a played run borrows from the records, each fact its seed "
    "holds, and each field its comparison masks, under the issue that owns "
    "removing it. A masked field no issue owns yet is listed under its domain "
    "tag. A run plays alone once it admits none of them.\n"
)


def _listed(label: str, items: Sequence[str]) -> str:
    if not items:
        return ""
    lines = "".join(f"  - {item}\n" for item in items)
    return f"- {label}:\n{lines}"


def admitted_markdown(
    owners: Sequence[Owned], tags: Sequence[Tagged] = ()
) -> str:
    sections = (
        f"\n#### [#{owner.issue}]({ISSUES}/{owner.issue})\n\n"
        + _listed("Borrowed", owner.borrowed)
        + _listed("Held by the seed", owner.seed_held)
        + _listed("Masked", owner.masked)
        for owner in owners
    )
    by_tag = (
        f"\n#### Domain {group.tag}\n\n" + _listed("Masked", group.masked)
        for group in tags
    )
    return ADMITTED_HEADING + "".join(sections) + "".join(by_tag)
