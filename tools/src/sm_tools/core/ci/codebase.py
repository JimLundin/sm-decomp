from itertools import groupby

from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import OrderedMapping, OrderedSequence

lazy from sm_tools.core.repository.data import Stretch

type Row = FrozenOrderedDict[str, str | int | bool]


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
    return FrozenList.of(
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
    return FrozenOrderedDict.of_pairs(
        (name, sum(1 for _ in commits)) for name, commits in groupby(names)
    )


def frontier_rows(
    reached: OrderedSequence[tuple[str, int]],
) -> OrderedSequence[Row]:
    days = FrozenOrderedDict(source=reached)
    return FrozenList.of(
        FrozenOrderedDict.of({"date": date, "frame": frame})
        for date, frame in days.items()
    )


def commit_rows(log: str) -> OrderedSequence[Row]:
    return FrozenList.of(
        FrozenOrderedDict.of({"date": date, "commits": count})
        for date, count in changes(log).items()
    )
