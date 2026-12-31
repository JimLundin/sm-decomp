from itertools import groupby
from typing import Final
lazy from pathlib import PurePosixPath

from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import OrderedMapping, OrderedSequence

lazy from sm_tools.core.repository.data import Stretch
lazy from sm_tools.core.repository.files import File

type Row = FrozenOrderedDict[str, str | int | bool]
RUST: Final = "Rust"


def percent(frames: int, *, total: int) -> str:
    if frames <= 0 or total <= 0:
        tenths = 0
    elif frames >= total:
        tenths = 1000
    else:
        tenths = min(max(frames * 1000 // total, 1), 999)
    return f"{tenths // 10}.{tenths % 10}%"


def stretch_rows(
    stretches: OrderedSequence[Stretch],
    *,
    reach: int,
) -> OrderedSequence[Row]:
    return FrozenList(
        FrozenOrderedDict.of({
            "name": stretch.name,
            "first": first,
            "last": last,
            "held": max(min(reach, last) - first + 1, 0),
            "issue": stretch.issue,
        })
        for stretch, (first, last) in (
            (stretch, stretch.frames) for stretch in stretches
        )
    )


def changes(log: str) -> OrderedMapping[str, int]:
    names = sorted(line for line in log.splitlines() if line)
    return FrozenOrderedDict(
        (name, sum(1 for _ in commits)) for name, commits in groupby(names)
    )


def code_map(
    files: OrderedMapping[PurePosixPath, File],
    *,
    changed: OrderedMapping[str, int],
) -> OrderedSequence[Row]:
    return FrozenList(
        FrozenOrderedDict.of({
            "path": path.as_posix(),
            "lines": file.counts.code,
            "tests": file.role == "test",
            "changes": changed.get(path.as_posix(), 0),
        })
        for path, file in files.items()
        if file.language == RUST
        and file.crate is not None
        and file.counts is not None
    )
