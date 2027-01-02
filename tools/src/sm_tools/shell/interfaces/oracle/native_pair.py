from hashlib import sha256
from pathlib import Path
from typing import NotRequired, ReadOnly, TypedDict

from std.codec import TomlValue
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.replay_data import ROW
from sm_tools.core.oracle.raw_record import full_refusal
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    read_bytes,
)
from sm_tools.shell.application.repository_data import read, seed_start
from sm_tools.shell.interfaces.oracle.recording import (
    LockRow,
    Segment,
    write_lock,
)


class Edit(TypedDict, closed=True):
    operation: str
    reference_samples: tuple[int, int]
    edit_samples: tuple[int, int]
    changed_samples: int


class NativePair(TypedDict, extra_items=ReadOnly[TomlValue]):
    candidate_row: str
    preceding_record_sha256: str
    candidate_pad_sha256: str
    edit: NotRequired[Edit]


class Lock(TypedDict, extra_items=TomlValue):
    row: FrozenList[LockRow]


def branch_pads(source: bytes, edit: Edit) -> bytes:
    operation = edit.get("operation")
    if operation != "oppose-dominant-horizontal":
        message = "pad_edit_operation"
        raise ValueError(message)
    samples = FrozenList.of(source.splitlines(keepends=True))
    start, end = edit.get("reference_samples")
    first, stop = edit.get("edit_samples")
    if start < 0 or not start <= first < stop <= end or end >= len(samples):
        message = "pad_edit_window"
        raise ValueError(message)
    axes = FrozenList.of(int(word, 16) & 0x300 for word in samples[start:end])
    direction = 0x200 if axes.count(0x100) >= axes.count(0x200) else 0x100
    words = FrozenList.of(int(word, 16) for word in samples[first:stop])
    changes = FrozenList.of(
        (word, (word & ~0x300) | direction) for word in words
    )
    changed = sum(old != new for old, new in changes)
    if changed != edit.get("changed_samples"):
        message = "pad_edit_count"
        raise ValueError(message)
    replacement = FrozenList.of(
        f"{new:04x}\n".encode("ascii") for _, new in changes
    )
    return b"".join((*samples[:first], *replacement, *samples[stop:]))


def copy_pinned(
    source: Path,
    folder: Path,
    *,
    part: Path,
    digest: str,
    reason: str,
) -> bytes:
    original = source / part
    data = read_bytes(original)
    if sha256(data).hexdigest() != digest:
        raise ValueError(reason)
    if part.suffix == ".record" and (refusal := full_refusal(data)):
        message = f"{part}: {refusal}"
        raise ValueError(message)
    destination = folder / part
    ensure_directory(destination.parent)
    _ = file_task(destination.write_bytes, data)
    return data


def candidate_pads(
    source: bytes,
    recipe: NativePair,
    *,
    pads: Path | None,
    frames: int,
) -> bytes:
    edit = recipe.get("edit")
    if pads is None and edit is not None:
        candidate = branch_pads(source, edit)
    elif pads is not None and edit is None:
        candidate = pads.read_bytes()
    else:
        message = "choose_embedded_edit_or_supplied_pads"
        raise ValueError(message)
    if len(candidate.splitlines()) != frames + 1:
        message = "candidate_preview_pad"
        raise ValueError(message)
    if candidate == source:
        message = "unchanged_pads"
        raise ValueError(message)
    if sha256(candidate).hexdigest() != recipe.get("candidate_pad_sha256"):
        message = "candidate_pad_pin"
        raise ValueError(message)
    return candidate


def copy_start(
    segment: Segment,
    source: Path,
    *,
    stock: LockRow,
    preceding: str,
) -> None:
    name, number = seed_start(
        segment.lock, identity=segment.row, start=stock.get("start")
    )
    if ROW.fullmatch(name) is None:
        message = "seed_name"
        raise ValueError(message)
    seed = Path("seeds") / name / f"{number:04d}.lss"
    match stock.get("seed_record"):
        case None:
            message = "native_seed_required"
            raise ValueError(message)
        case pin:
            pass
    _ = copy_pinned(
        source,
        segment.folder,
        part=seed.with_suffix(".record"),
        digest=preceding,
        reason="seed_record_pin",
    )
    _ = copy_pinned(
        source, segment.folder, part=seed, digest=pin, reason="seed_pin"
    )


def stock_row(segment: Segment, candidate: str) -> LockRow:
    lock = read(segment.lock, schema=Lock)
    rows = lock.get("row")
    if ROW.fullmatch(candidate) is None:
        message = "candidate_row"
        raise ValueError(message)
    if not all(row.get("id") != candidate for row in rows):
        message = "duplicate_row"
        raise ValueError(message)
    [stock] = FrozenList.of(row for row in rows if row.get("id") == segment.row)
    if "seed_words" in stock:
        message = "seed_edits_require_separate_evidence"
        raise ValueError(message)
    return stock


def prepare(
    segment: Segment,
    source: Path,
    *,
    recipe: NativePair,
    output: Path,
    pads: Path | None = None,
) -> Path:
    candidate = recipe.get("candidate_row")
    stock = stock_row(segment, candidate)
    copy_start(
        segment,
        source,
        stock=stock,
        preceding=recipe.get("preceding_record_sha256"),
    )
    pad = Path("pads") / f"{segment.row}.pads"
    data = copy_pinned(
        source,
        segment.folder,
        part=pad,
        digest=stock.get("pads"),
        reason="source_pad_pin",
    )
    if len(data.splitlines()) != stock.get("frames") + 1:
        message = "preview_pad"
        raise ValueError(message)
    edited = segment.folder / "pads" / f"{candidate}.pads"
    candidate_data = candidate_pads(
        data, recipe, pads=pads, frames=stock.get("frames")
    )
    digest = recipe.get("candidate_pad_sha256")
    _ = edited.write_bytes(candidate_data)
    return write_lock(
        output,
        template=segment.lock,
        rows=FrozenList(
            stock,
            FrozenOrderedDict.of({**stock, "id": candidate, "pads": digest}),
        ),
    )
