from hashlib import sha256
from pathlib import Path

import pytest
from stair_case import FIRST_CUT, LockRow
from stair_native import verify_window


@pytest.fixture
def captured(tmp_path: Path) -> tuple[LockRow, Path, Path, bytes]:
    pads = tmp_path / "input.pads"
    seed = tmp_path / "seed.lss"
    effective = b"0100\n0200\n0000\n"
    pads.write_bytes(effective)
    seed.write_bytes(b"saved checkpoint")
    row: LockRow = {
        "id": "hold-6",
        "start": "short-landing:0",
        "seed_record": sha256(seed.read_bytes()).hexdigest(),
        "pads": sha256(effective).hexdigest(),
        "frames": 2,
    }
    return row, pads, seed, b"0000\n" * FIRST_CUT + effective


def test_binds_the_exact_stream_and_checkpoint(captured):
    verify_window(*captured, FIRST_CUT + 1)


def test_refuses_a_changed_checkpoint_pin(captured):
    row, pads, seed, full = captured
    row["seed_record"] = "0" * 64
    with pytest.raises(ValueError):
        verify_window(row, pads, seed, full, FIRST_CUT + 1)


def test_refuses_a_different_stream_even_when_repinned(captured):
    row, pads, seed, full = captured
    changed = b"0100\n0200\n0400\n"
    pads.write_bytes(changed)
    row["pads"] = sha256(changed).hexdigest()
    with pytest.raises(ValueError):
        verify_window(row, pads, seed, full, FIRST_CUT + 1)
