import re
from itertools import accumulate
from re import MULTILINE
from typing import Final, final
lazy from collections.abc import Mapping, Sequence

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSet,
)
from std.record import record

from sm_tools.repository.core.markdown import link_only, parse

DASHES: Final = FrozenList(("\u2014", "\u2013"))
MAX_COLUMNS: Final = 100
HUNK: Final = re.compile(r"@@ -\S+ \+(\d+)")
SECTION: Final = re.compile(r"^diff --git ", MULTILINE)


@final
@record
class Added:
    path: str
    number: int
    line: str


@final
@record
class Numbered:
    line: str
    number: int


def line_findings(
    line: str, *, where: str, prose: bool = True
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


def following(previous: Numbered) -> int:
    if hunk := HUNK.match(previous.line):
        return int(hunk.group(1))
    if previous.line.startswith("+"):
        return previous.number + 1
    return previous.number


def numbered(previous: Numbered, line: str) -> Numbered:
    return Numbered(line=line, number=following(previous))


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
    return FrozenList(
        Added(path=path, number=found.number, line=found.line[1:])
        for found in accumulate(
            f"@@{body}".splitlines(),
            numbered,
            initial=Numbered(line="", number=0),
        )
        if found.line.startswith("+")
    )


def added_lines(diff: str) -> FrozenList[Added]:
    return FrozenList(
        line for section in SECTION.split(diff) for line in file_lines(section)
    )


def changed_numbers(diff: str) -> FrozenOrderedDict[str, FrozenOrderedSet[int]]:
    added = added_lines(diff)
    return FrozenOrderedDict(
        (
            path,
            FrozenOrderedSet(
                line.number for line in added if line.path == path
            ),
        )
        for path in FrozenOrderedSet(line.path for line in added)
    )


def doc_findings(
    text: str, *, path: str, numbers: OrderedSet[int]
) -> FrozenList[str]:
    document = parse(text)
    non_prose = document.non_prose_lines()
    return FrozenList(
        finding
        for number, line in enumerate(document.lines, 1)
        if number in numbers
        for finding in line_findings(
            line, where=f"{path}:{number}", prose=number not in non_prose
        )
    )


def all_lines(text: str) -> FrozenOrderedSet[int]:
    return FrozenOrderedSet(range(1, len(text.splitlines()) + 1))


def reported(found: Sequence[str]) -> FrozenList[str]:
    return FrozenList(f"prereview: {finding}" for finding in found)


def finding_status(found: Sequence[str]) -> int:
    return 1 if found else 0


def changed_docs(
    diff: str, *, untracked: Mapping[str, str]
) -> FrozenOrderedDict[str, FrozenOrderedSet[int]]:
    return FrozenOrderedDict.of({
        **changed_numbers(diff),
        **{path: all_lines(text) for path, text in untracked.items()},
    })
