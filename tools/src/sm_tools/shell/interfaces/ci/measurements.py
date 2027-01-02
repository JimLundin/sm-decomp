import sys
from functools import reduce
from hashlib import sha256
from operator import attrgetter
from pathlib import Path
from re import fullmatch
from time import time_ns
from typing import Final, TypedDict, final
lazy from collections.abc import Iterable, Iterator

from std.codec import Json, JsonValue
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Ok, catching
from std.schema import camel, keyed
from std.telemetry import TELEMETRY
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.steps import LANGUAGES
from sm_tools.core.engine_runner import timing
from sm_tools.shell.application.io import file_task, is_file, matching_files

PACKAGES: Final = (
    "checks",
    "librarian",
    "standards-cli",
    "standards-python",
    "standards-rust",
    "standards-typescript",
    "std",
)
CONFIG: Final = "Loading configuration file at "
CACHE: Final = "/librarian/deps/"
MAX_FILE: Final = 4 * 1024 * 1024
MAX_FILES: Final = 16
SECOND: Final = 1_000_000_000


def dependency(line: str) -> bool:
    return line.startswith(CONFIG) and CACHE in line


def dependency_summary(lines: Iterable[str]) -> None:
    selected = FrozenList.of(
        tail.strip()
        for line in lines
        if dependency(line)
        for _, _, tail in (line.rpartition(CACHE),)
    )
    matches = FrozenList.of(
        match.group(1, 2, 3, 4)
        for path in selected
        if (
            match := fullmatch(
                r"([a-z-]+)/([a-f0-9]{40})/([a-f0-9]{64})/\.([a-f0-9]{64})-[^/]+/pyrightconfig\.json",
                path,
            )
        )
    )
    if not (
        len(selected) == len(matches) == len(PACKAGES)
        and FrozenList.of(sorted(name for name, *_ in matches)) == PACKAGES
        and len(FrozenOrderedSet.of(env for _, _, env, _ in matches)) == 1
    ):
        return
    canonical = "\n".join("/".join(row) for row in sorted(matches))
    digest = sha256(canonical.encode()).hexdigest()
    _ = sys.stderr.write(f"DEPENDENCIES ci v1 {digest}\n")


class Attribute(TypedDict, extra_items=JsonValue):
    key: str
    value: FrozenOrderedDict[str, JsonValue]


@keyed(camel)
class Span(TypedDict, extra_items=JsonValue):
    name: str
    start_time_unix_nano: str
    end_time_unix_nano: str
    attributes: FrozenList[Attribute]


class Batch(TypedDict, extra_items=JsonValue):
    spans: tuple[Span]


@keyed(camel)
class Resource(TypedDict, extra_items=JsonValue):
    scope_spans: tuple[Batch]


@keyed(camel)
class Trace(TypedDict, extra_items=JsonValue):
    resource_spans: tuple[Resource]


@final
@record
class Interval:
    subject: str
    units: int
    start: int
    end: int


def tag(span: Span, key: str, *, field: str = "stringValue") -> str:
    [attribute] = (
        pair.get("value")
        for pair in span.get("attributes")
        if pair.get("key") == key
    )
    match attribute.get(field):
        case str() as value:
            return value
        case _:
            raise ValueError


def interval(line: str) -> Interval | None:
    match Json(Trace).parse(line):
        case Ok(trace):
            [resource] = trace.get("resource_spans")
            [batch] = resource.get("scope_spans")
            [span] = batch.get("spans")
        case _:
            raise ValueError
    if span.get("name") != "check":
        return None
    language = tag(span, "language")
    check = tag(span, "check")
    if language not in LANGUAGES or not fullmatch(r"[a-z][a-z-]*", check):
        raise ValueError
    return Interval(
        subject=f"{language} {check}",
        units=int(tag(span, "units", field="intValue")),
        start=int(span.get("start_time_unix_nano")),
        end=int(span.get("end_time_unix_nano")),
    )


def traces(home: Path) -> FrozenOrderedSet[Path]:
    folder = home / TELEMETRY.relative_to("~") / "standards"
    return FrozenOrderedSet.of(matching_files(folder, "traces-*.jsonl"))


def read_intervals(path: Path) -> Iterator[Interval]:
    if file_task(path.is_symlink) or not is_file(path):
        raise ValueError
    with file_task(path.open, "rb") as source:
        data = file_task(source.read, MAX_FILE)
        if file_task(source.read, 1):
            raise ValueError
    return (
        item for line in data.decode().splitlines() if (item := interval(line))
    )


def extend(state: tuple[int, int], row: Interval) -> tuple[int, int]:
    total, end = state
    return total + max(0, row.end - max(end, row.start)), max(end, row.end)


def coverage(rows: OrderedSequence[Interval]) -> int:
    ordered = sorted(rows, key=attrgetter("start"))
    total, _ = reduce(extend, ordered, (0, 0))
    return total


@final
@record
class Sample:
    home: Path
    previous: FrozenOrderedSet[Path]
    start: int


@catching(OSError)
def begin(home: Path) -> Sample:
    return Sample(home=home, previous=traces(home), start=time_ns())


@catching(OSError, ValueError, RecursionError)
def summarize(sample: Sample, expected: OrderedMapping[str, int]) -> None:
    end = time_ns()
    fresh = traces(sample.home) - sample.previous
    if not fresh or len(fresh) > MAX_FILES or not expected:
        return
    rows = FrozenList.of(row for path in fresh for row in read_intervals(path))
    if (
        len(rows) != len(expected)
        or len(FrozenOrderedSet.of(row.subject for row in rows)) != len(rows)
        or any(
            not sample.start <= row.start <= row.end <= end
            or row.units != expected.get(row.subject)
            for row in rows
        )
    ):
        return
    for row in sorted(rows, key=attrgetter("subject")):
        line = timing(
            f"ci check {row.subject}", seconds=(row.end - row.start) / SECOND
        )
        _ = sys.stderr.write(f"{line}\n")
    other = timing(
        "ci outside-checks",
        seconds=(end - sample.start - coverage(rows)) / SECOND,
    )
    _ = sys.stderr.write(f"{other}\n")
