from hashlib import sha256
from pathlib import Path
from typing import Literal, NotRequired, TypedDict

from std.collections import FrozenList
from std.schema import TomlValue

from sm_tools.oracle.core.record_caches import ROW
from sm_tools.oracle.shell.recording import LockRow, Segment, write_lock
from sm_tools.shell.repository_data import read, seed_start


class Edit(TypedDict, closed=True):
    operation: Literal["oppose-dominant-horizontal"]
    reference_samples: tuple[int, int]
    edit_samples: tuple[int, int]
    changed_samples: int


class NativePair(TypedDict):
    candidate_row: str
    preceding_record_sha256: str
    candidate_pad_sha256: str
    edit: NotRequired[Edit]


class Lock(TypedDict, extra_items=TomlValue):
    row: FrozenList[LockRow]


def branch_pads(source: bytes, edit: Edit) -> bytes:
    samples = FrozenList(source.splitlines(keepends=True))
    start, end = edit.get("reference_samples")
    first, stop = edit.get("edit_samples")
    if not 0 <= start <= first < stop <= end < len(samples):
        raise ValueError("pad_edit_window")
    axes = FrozenList(int(word, 16) & 0x300 for word in samples[start:end])
    direction = 0x200 if axes.count(0x100) >= axes.count(0x200) else 0x100
    edited = FrozenList(
        (int(word, 16) & ~0x300) | direction for word in samples[first:stop]
    )
    changed = sum(
        new != int(old, 16)
        for new, old in zip(edited, samples[first:stop], strict=True)
    )
    if not changed == edit.get("changed_samples"):
        raise ValueError("pad_edit_count")
    replacement = FrozenList(f"{word:04x}\n".encode("ascii") for word in edited)
    return b"".join((*samples[:first], *replacement, *samples[stop:]))


def copy_pinned(
    source: Path, folder: Path, part: Path, digest: str, reason: str
) -> bytes:
    original = source / part
    data = original.read_bytes()
    if sha256(data).hexdigest() != digest:
        raise ValueError(reason)
    destination = folder / part
    destination.parent.mkdir(parents=True, exist_ok=True)
    _ = destination.write_bytes(data)
    return data


def candidate_pads(
    source: bytes, recipe: NativePair, *, pads: Path | None, frames: int
) -> bytes:
    edit = recipe.get("edit")
    if pads is None and edit is not None:
        candidate = branch_pads(source, edit)
    elif pads is not None and edit is None:
        candidate = pads.read_bytes()
    else:
        raise ValueError("choose_embedded_edit_or_supplied_pads")
    if len(candidate.splitlines()) != frames + 1:
        raise ValueError("candidate_preview_pad")
    if candidate == source:
        raise ValueError("unchanged_pads")
    if sha256(candidate).hexdigest() != recipe.get("candidate_pad_sha256"):
        raise ValueError("candidate_pad_pin")
    return candidate


def prepare(
    segment: Segment,
    source: Path,
    recipe: NativePair,
    *,
    output: Path,
    pads: Path | None = None,
) -> Path:
    candidate = recipe.get("candidate_row")
    lock = read(segment.lock, schema=Lock)
    rows = lock.get("row")
    if ROW.fullmatch(candidate) is None:
        raise ValueError("candidate_row")
    if not all(row.get("id") != candidate for row in rows):
        raise ValueError("duplicate_row")
    (stock,) = FrozenList(row for row in rows if row.get("id") == segment.row)
    if "seed_words" in stock:
        raise ValueError("seed_edits_require_separate_evidence")
    name, number = seed_start(
        segment.lock, identity=segment.row, start=stock.get("start")
    )
    if ROW.fullmatch(name) is None:
        raise ValueError("seed_name")
    seed = Path("seeds") / name / f"{number:04d}.lss"
    pin = stock.get("seed_record")
    if pin is None:
        raise ValueError("native_seed_required")
    _ = copy_pinned(source, segment.folder, seed, pin, "seed_pin")
    _ = copy_pinned(
        source,
        segment.folder,
        seed.with_suffix(".record"),
        recipe.get("preceding_record_sha256"),
        "seed_record_pin",
    )
    pad = Path("pads") / f"{segment.row}.pads"
    data = copy_pinned(source, segment.folder, pad, stock.get("pads"), "source_pad_pin")
    if len(data.splitlines()) != stock.get("frames") + 1:
        raise ValueError("preview_pad")
    edited = segment.folder / "pads" / f"{candidate}.pads"
    candidate_data = candidate_pads(data, recipe, pads=pads, frames=stock.get("frames"))
    digest = recipe.get("candidate_pad_sha256")
    _ = edited.write_bytes(candidate_data)
    return write_lock(
        output,
        template=segment.lock,
        rows=(stock, {**stock, "id": candidate, "pads": digest}),
    )
