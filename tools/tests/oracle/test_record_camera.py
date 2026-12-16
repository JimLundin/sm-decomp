from pathlib import Path

from sm_tools.oracle.shell.record_camera import Index, Recipe, catalogue
from sm_tools.oracle.shell.recording import INDEX
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.repository_data import read


def test_catalogue_distinguishes_adjacent_cuts(tmp_path: Path) -> None:
    recipe = read(ROOT / "scenarios/replay/authoring/camera-follow.toml", schema=Recipe)
    stock = next(
        case
        for case in read(INDEX, schema=Index)["case"]
        if case["id"] == recipe["case"]
    )
    start = stock["end"]
    assert start == {"cut_inclusive": 1216}
    index, _ = catalogue(tmp_path, {**recipe, "cut": 1217}, predecessor="0" * 64)
    cases = read(index, schema=Index)["case"]
    assert stock in cases
    candidate = next(case for case in cases if case["id"] == recipe["candidate_case"])
    assert candidate["start"] == {"source": "cache-cut", "frame": 1216}
    assert candidate["end"] == {"cut_inclusive": 1217}
    witness = candidate.get("ordinary_witness")
    assert witness is not None
    assert witness["source"] == {
        "row": recipe["candidate_row"],
        "cut": 1217,
        "preceding_wram_sha256": "0" * 64,
    }
