from hashlib import sha256
from pathlib import Path
from typing import Literal, NotRequired, TypedDict

from std.collections import FrozenList
from std.schema import TomlValue

from sm_tools.oracle.core.record_caches import ROW
from sm_tools.oracle.shell.recording import Segment, lock_header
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


class LockRow(TypedDict, extra_items=TomlValue):
    id: str
    start: str
    pads: str
    frames: int
    seed_record: NotRequired[str]


class Lock(TypedDict, extra_items=TomlValue):
    row: FrozenList[LockRow]


def require(condition: bool, reason: str) -> None:
    if not condition:
        raise ValueError(reason)


def branch_pads(source: bytes, edit: Edit) -> bytes:
    samples = FrozenList(source.splitlines(keepends=True))
    start, end = edit["reference_samples"]
    first, stop = edit["edit_samples"]
    require(0 <= start <= first < stop <= end < len(samples), "pad_edit_window")
    axes = FrozenList(int(word, 16) & 0x300 for word in samples[start:end])
    direction = 0x200 if axes.count(0x100) >= axes.count(0x200) else 0x100
    edited = FrozenList(
        (int(word, 16) & ~0x300) | direction for word in samples[first:stop]
    )
    changed = sum(
        new != int(old, 16)
        for new, old in zip(edited, samples[first:stop], strict=True)
    )
    require(changed == edit["changed_samples"], "pad_edit_count")
    replacement = FrozenList(f"{word:04x}\n".encode("ascii") for word in edited)
    return b"".join((*samples[:first], *replacement, *samples[stop:]))


def copy_pinned(
    source: Path, folder: Path, part: Path, digest: str, reason: str
) -> bytes:
    original = source / part
    data = original.read_bytes()
    require(sha256(data).hexdigest() == digest, reason)
    destination = folder / part
    destination.parent.mkdir(parents=True, exist_ok=True)
    _ = destination.write_bytes(data)
    return data


def prepare(
    segment: Segment,
    source: Path,
    recipe: NativePair,
    *,
    output: Path,
    pads: Path | None = None,
) -> Path:
    candidate = recipe["candidate_row"]
    lock = read(segment.lock, schema=Lock)
    rows = lock["row"]
    require(ROW.fullmatch(candidate) is not None, "candidate_row")
    require(all(row["id"] != candidate for row in rows), "duplicate_row")
    (stock,) = FrozenList(row for row in rows if row["id"] == segment.row)
    require("seed_words" not in stock, "seed_edits_require_separate_evidence")
    name, number = seed_start(segment.lock, identity=segment.row, start=stock["start"])
    require(ROW.fullmatch(name) is not None, "seed_name")
    seed = Path("seeds") / name / f"{number:04d}.lss"
    pin = stock.get("seed_record")
    if pin is None:
        raise ValueError("native_seed_required")
    _ = copy_pinned(source, segment.folder, seed, pin, "seed_pin")
    _ = copy_pinned(
        source,
        segment.folder,
        seed.with_suffix(".record"),
        recipe["preceding_record_sha256"],
        "seed_record_pin",
    )
    pad = Path("pads") / f"{segment.row}.pads"
    data = copy_pinned(source, segment.folder, pad, stock["pads"], "source_pad_pin")
    require(len(data.splitlines()) == stock["frames"] + 1, "preview_pad")
    edited = segment.folder / "pads" / f"{candidate}.pads"
    edit = recipe.get("edit")
    if pads is None and edit is not None:
        candidate_data = branch_pads(data, edit)
    elif pads is not None and edit is None:
        candidate_data = pads.read_bytes()
    else:
        raise ValueError("choose_embedded_edit_or_supplied_pads")
    require(
        len(candidate_data.splitlines()) == stock["frames"] + 1, "candidate_preview_pad"
    )
    require(candidate_data != data, "unchanged_pads")
    digest = sha256(candidate_data).hexdigest()
    require(digest == recipe["candidate_pad_sha256"], "candidate_pad_pin")
    _ = edited.write_bytes(candidate_data)
    output.parent.mkdir(parents=True, exist_ok=True)
    row_text = "".join(
        f'\n[[row]]\nid = "{name}"\nstart = "{stock["start"]}"\n'
        + f'seed_record = "{pin}"\npads = "{pad_pin}"\nframes = {stock["frames"]}\n'
        for name, pad_pin in ((segment.row, stock["pads"]), (candidate, digest))
    )
    _ = output.write_text(lock_header(segment.lock) + row_text, encoding="utf-8")
    return output
