from pathlib import Path
from typing import Final, final

import pytest
from std.collections import FrozenList, OrderedSequence
from std.record import record
from std.result import Err, raised

from sm_tools.core.oracle.moonfall import Motion, Window, descent, observations
from sm_tools.shell.interfaces.oracle import record_moonfall
from tests.oracle import raw_packets
from tests.oracle.raw_packets import APU, PPU


@final
@record
class CaptureFiles:
    row: str
    folder: Path
    tools: Path
    data: Path


WINDOW: Final = Window(
    first_cut=30,
    jump_cut=31,
    turn_cut=32,
    spin_cut=33,
    end_cut=35,
    minimum_descent_pixels=6,
)
PREFIX: Final = FrozenList((Motion(0, 0), Motion(16, 0), Motion(14, 0)))
MISS: Final = FrozenList((*PREFIX, Motion(0, 0)))
CONTROL: Final = FrozenList((
    *PREFIX,
    Motion(3, 0),
    Motion(3, 393215),
    Motion(3, 786431),
))


def test_sparse_words_hold_until_their_own_next_change() -> None:
    text = """  row frame 0: $0a1e=0x1080
  row frame 0: $0afa=0x0001
  row frame 0: $0afc=0x0003
  row frame 2: $0a1e=0x0300
  row frame 2: $0afc=0x0007"""
    assert raised(observations(text, count=3)) == FrozenList((
        Motion(16, 65539),
        Motion(16, 65539),
        Motion(3, 65543),
    ))
    assert isinstance(observations(text, count=2), Err)
    _, _, incomplete = text.partition("\n")
    assert isinstance(observations(incomplete, count=3), Err)


def test_six_pixel_crossing_requires_the_original_and_changed_turns() -> None:
    assert raised(descent(WINDOW, control=CONTROL, without_jump=MISS)) == 6
    assert isinstance(
        descent(WINDOW, control=CONTROL, without_jump=CONTROL[:4]), Err
    )
    assert isinstance(
        descent(WINDOW, control=CONTROL[:-1], without_jump=MISS), Err
    )


@pytest.mark.parametrize(
    ("cut", "changed"),
    FrozenList((
        (1, Motion(0, 0)),
        (2, Motion(3, 0)),
        (3, Motion(3, 1)),
        (4, Motion(0, 393215)),
        (4, Motion(3, -1)),
        (4, Motion(3, 393216)),
        (5, Motion(3, 786430)),
    )),
)
def test_moonfall_rejects_changed_control(cut: int, changed: Motion) -> None:
    control = FrozenList((*CONTROL[:cut], changed, *CONTROL[cut + 1 :]))
    assert isinstance(descent(WINDOW, control=control, without_jump=MISS), Err)


@pytest.mark.parametrize(
    ("streams", "reason"),
    FrozenList((
        (APU, ""),
        (PPU, "expected full OHR2"),
        (APU[:-1], "APU length"),
    )),
    ids=("ppu-and-apu", "ppu-only", "short-apu"),
)
def test_checkpoints_validate_full_ppu_and_apu_before_use(
    tmp_path: Path,
    streams: bytes,
    reason: str,
) -> None:
    def capture(command: OrderedSequence[str], *, temp: Path, row: str) -> str:
        assert temp == tmp_path
        assert row == "row"
        assert "--streams" in command
        *_, destination, _, _ = command
        output = Path(destination)
        for index, section in (("0000", streams), ("0001", APU)):
            _ = (output / f"{index}.lss").write_bytes(b"synthetic state")
            _ = (output / f"{index}.record").write_bytes(
                raw_packets.record() + section
            )
        return ""

    run = CaptureFiles(
        row="row",
        data=tmp_path,
        tools=tmp_path,
        folder=tmp_path,
    )
    if reason:
        with pytest.raises(ValueError, match=reason):
            _ = record_moonfall.checkpoints(
                run,
                samples=FrozenList((0, 0, 0)),
                start=1,
                first=2,
                record=capture,
            )
    else:
        assert record_moonfall.checkpoints(
            run, samples=FrozenList((0, 0, 0)), start=1, first=2, record=capture
        ) == (
            tmp_path / "checkpoints/0000.lss",
            tmp_path / "checkpoints/0001.lss",
        )
