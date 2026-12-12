import re
from dataclasses import dataclass
lazy from collections.abc import Mapping, Sequence

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    grouped,
)

from sm_tools.repository.core.markdown import link_only, parse

DASHES = FrozenList(("\u2014", "\u2013"))
MAX_COLUMNS = 100
HUNK = re.compile(r"@@ -\S+ \+(\d+)")
SECTION = re.compile(r"^diff --git ", re.MULTILINE)


@dataclass(frozen=True, slots=True)
class Added:
    path: str
    number: int
    line: str


def line_findings(
    where: str, line: str, *, prose: bool = True
) -> FrozenList[str]:
    dash = any(dash in line for dash in DASHES)
    long = (
        prose
        and len(line) > MAX_COLUMNS
        and not line.lstrip().startswith("|")
        and not link_only(line)
    )
    return FrozenList((
        *((f"{where}: a dash",) if dash else ()),
        *(
            (f"{where}: {len(line)} columns, over {MAX_COLUMNS}",)
            if long
            else ()
        ),
    ))


def file_lines(section: str) -> FrozenList[Added]:
    header, _, body = section.partition("\n@@")
    path = next(
        (
            line.removeprefix("+++ b/")
            for line in header.splitlines()
            if line.startswith("+++ ")
        ),
        "",
    )
    added: list[Added] = []
    number = 0
    for line in f"@@{body}".splitlines():
        if hunk := HUNK.match(line):
            number = int(hunk.group(1))
        elif line.startswith("+"):
            added.append(Added(path, number, line[1:]))
            number += 1
    return FrozenList(added)


def added_lines(diff: str) -> FrozenList[Added]:
    return FrozenList(
        line for section in SECTION.split(diff) for line in file_lines(section)
    )


def added_path(added: Added) -> str:
    return added.path


def changed_numbers(diff: str) -> FrozenOrderedDict[str, FrozenOrderedSet[int]]:
    changed = grouped(added_lines(diff), by=added_path)
    return FrozenOrderedDict(
        (path, FrozenOrderedSet(added.number for added in lines))
        for path, lines in changed.items()
    )


def doc_findings(
    path: str, text: str, numbers: FrozenOrderedSet[int]
) -> FrozenList[str]:
    document = parse(text)
    non_prose = document.non_prose_lines()
    return FrozenList(
        finding
        for number, line in enumerate(document.lines, 1)
        if number in numbers
        for finding in line_findings(
            f"{path}:{number}", line, prose=number not in non_prose
        )
    )


def all_lines(text: str) -> FrozenOrderedSet[int]:
    return FrozenOrderedSet(range(1, len(text.splitlines()) + 1))


def reported(found: Sequence[str]) -> FrozenList[str]:
    return FrozenList(f"prereview: {finding}" for finding in found)


def finding_status(found: Sequence[str]) -> int:
    return 1 if found else 0


def changed_docs(
    diff: str, untracked: Mapping[str, str]
) -> FrozenOrderedDict[str, FrozenOrderedSet[int]]:
    return FrozenOrderedDict({
        **changed_numbers(diff),
        **{path: all_lines(text) for path, text in untracked.items()},
    })
