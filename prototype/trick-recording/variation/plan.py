from collections.abc import Iterator
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path

import msgspec


class Plan(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    case: str
    edit_sample: int
    first_cut: int
    last_cut: int
    durations: tuple[int, ...]
    budget: int
    operation: str = "oppose-dominant-horizontal"


@dataclass(frozen=True)
class Variant:
    duration: int
    id: str


def read_plan(path: Path) -> Plan:
    return msgspec.toml.decode(path.read_bytes(), type=Plan)


def effective_pads(stock: bytes, edited: bytes, start: int, duration: int) -> bytes:
    base = stock.splitlines(keepends=True)
    change = edited.splitlines(keepends=True)
    stop = start + duration
    if not (0 <= start <= stop < min(len(base), len(change))):
        raise ValueError("Edit exceeds the recorded inputs or consumes the preview")
    return b"".join(base[:start] + change[start:stop] + base[stop:])


def variants(
    plan: Plan,
    stock: bytes,
    edited: bytes,
    *,
    origin: int,
    editable: tuple[int, int],
    operation: str = "oppose-dominant-horizontal",
) -> Iterator[Variant]:
    if not (
        plan.durations and plan.durations[0] == 0 and len(plan.durations) <= plan.budget
    ):
        raise ValueError("List the stock control first and budget for every duration")
    if not (
        origin <= plan.first_cut <= plan.last_cut < origin + len(stock.splitlines()) - 1
    ):
        raise ValueError("Observation window exceeds the stock recording")
    first, stop = editable
    if plan.edit_sample != first or any(
        n < 0 or first + n > stop or (n and first + n - 1 > plan.last_cut)
        for n in plan.durations
    ):
        raise ValueError("Edit lies outside the pinned recipe or recording window")
    if plan.operation != operation or operation != "oppose-dominant-horizontal":
        raise ValueError("Unsupported controller edit")
    offset = first - origin
    if offset < 0 or stop - origin > len(edited.splitlines()):
        raise ValueError("Editable samples exceed the pinned streams")
    for stock_sample, edited_sample in zip(
        stock.splitlines()[offset : stop - origin],
        edited.splitlines()[offset : stop - origin],
        strict=True,
    ):
        left, right = int(stock_sample, 16), int(edited_sample, 16)
        if left != right and (
            (left ^ right) != 0x300 or (left & 0x300) not in (0x100, 0x200)
        ):
            raise ValueError(
                "Prepared variation changes buttons outside horizontal direction"
            )
    seen = set()
    for duration in plan.durations:
        pads = effective_pads(stock, edited, first - origin, duration)
        identity = sha256(pads).hexdigest()
        if identity not in seen:
            seen.add(identity)
            yield Variant(duration, identity)
