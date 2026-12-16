import tomllib
from pathlib import Path

from camera import INDEX, catalogue


def test_window_that_starts_at_the_stock_end(tmp_path):
    recipe = tomllib.loads(Path(__file__).with_name("camera.toml").read_text())
    stock = next(
        case
        for case in tomllib.loads(INDEX.read_text())["case"]
        if case["id"] == recipe["case"]
    )
    start = stock["end"]["cut_inclusive"]
    index, _ = catalogue(tmp_path, {**recipe, "cut": start + 1}, b"synthetic")
    cases = {case["id"]: case for case in tomllib.loads(index.read_text())["case"]}
    candidate = cases[recipe["candidate_case"]]
    assert cases[stock["id"]] == stock
    assert candidate["start"]["frame"] == start
    assert candidate["end"]["cut_inclusive"] == start + 1
    assert candidate["ordinary_witness"]["source"]["cut"] == start + 1
