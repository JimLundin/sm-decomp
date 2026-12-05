from pathlib import Path

lazy import pytest

from sm_tools.cleanroom.shell.cleanroom import run


def test_lexicon_writes_salted_inputs_for_the_scanner(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.chdir(tmp_path)
    for folder in (
        "logs",
        "crates/verify/src",
        "crates/data/src",
        "docs/behaviours",
    ):
        Path(folder).mkdir(parents=True)
    Path("crates/verify/src/source.rs").touch()
    Path("crates/data/src/pose.rs").touch()
    _ = Path("logs/fixture.txt").write_text(
        "$AA:9000\n;;; $9000: Synthetic Routine Marker\n", encoding="utf-8"
    )
    _ = Path("words").write_text(
        "sprocket # inline comment\n", encoding="utf-8"
    )
    _ = Path("routes").write_text("invented route\n", encoding="utf-8")

    summary, failed = run(
        ["lexicon", "logs", "--", "words", "routes"], salt="fixture"
    )

    assert not failed
    assert (
        summary
        == "lexicon: 2 addresses, 4 names, 0 code tables, 0 fields, 1 routes\n"
    )
    output = Path("tools/cleanroom/scan_lexicon")
    assert (output / "addresses").read_text(encoding="utf-8").splitlines() == [
        "7ccd69a354fa7cb1",
        "e25c1cc6a1ad7fda",
    ]
    assert (output / "routes").read_text(
        encoding="utf-8"
    ) == "14 3c5a3e06825d1fea\n"
