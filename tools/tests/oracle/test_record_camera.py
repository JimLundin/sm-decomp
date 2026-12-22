from hashlib import sha256
from pathlib import Path

import pytest
from std.collections import FrozenOrderedDict

from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.repository_data import LockRowId, read
from sm_tools.shell.interfaces.oracle.native_pair import copy_start
from sm_tools.shell.interfaces.oracle.record_camera import (
    Index,
    Recipe,
    catalogue,
)
from sm_tools.shell.interfaces.oracle.recording import INDEX, LockRow, Segment
from tests.oracle.raw_packets import PPU, patched, record


def test_catalogue_distinguishes_adjacent_cuts(tmp_path: Path) -> None:
    recipe = read(
        ROOT / "scenarios/replay/authoring/camera-follow.toml", schema=Recipe
    )
    stock = next(
        case
        for case in read(INDEX, schema=Index).get("case")
        if case.get("id") == recipe.get("case")
    )
    start = stock.get("end")
    assert start == FrozenOrderedDict.of({"cut_inclusive": 1216})
    index, _ = catalogue(tmp_path, recipe, cut=1217, predecessor="0" * 64)
    cases = read(index, schema=Index).get("case")
    assert stock in cases
    candidate = next(
        case for case in cases if case.get("id") == recipe.get("candidate_case")
    )
    assert candidate.get("start") == FrozenOrderedDict.of({
        "source": "cache-cut",
        "frame": 1216,
    })
    assert candidate.get("end") == FrozenOrderedDict.of({"cut_inclusive": 1217})
    witness = candidate.get("ordinary_witness")
    assert witness is not None
    assert witness.get("source") == FrozenOrderedDict.of({
        "row": recipe.get("candidate_row"),
        "cut": 1217,
        "preceding_wram_sha256": "0" * 64,
    })


def test_camera_predecessor_requires_current_record_even_if_pinned(
    tmp_path: Path,
) -> None:
    source = tmp_path / "source"
    seed = source / "seeds/capture/0001"
    seed.parent.mkdir(parents=True)
    state = b"synthetic state"
    _ = seed.with_suffix(".lss").write_bytes(state)
    row = LockRow(
        id=LockRowId("row"),
        start="capture:1",
        pads="",
        frames=1,
        seed_record=sha256(state).hexdigest(),
    )
    run = Segment(
        row="row",
        lock=tmp_path / "lock.toml",
        data=tmp_path,
        tools=tmp_path,
        folder=tmp_path / "work",
    )
    fresh = record() + PPU
    historical = patched(fresh, 0, b"OHR1")
    _ = seed.with_suffix(".record").write_bytes(historical)
    with pytest.raises(ValueError, match="missing OHR2 header"):
        copy_start(
            run, source, stock=row, preceding=sha256(historical).hexdigest()
        )
    destination = run.folder / seed.relative_to(source)
    assert not destination.with_suffix(".record").exists()
    assert not destination.with_suffix(".lss").exists()

    _ = seed.with_suffix(".record").write_bytes(fresh)
    copy_start(run, source, stock=row, preceding=sha256(fresh).hexdigest())
    assert destination.with_suffix(".record").read_bytes() == fresh
    assert destination.with_suffix(".lss").read_bytes() == state
