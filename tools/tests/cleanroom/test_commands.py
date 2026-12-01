import sys
from pathlib import Path

import msgspec
lazy import pytest

from sm_tools.cleanroom.shell.cleanroom import run
from sm_tools.cleanroom.shell.import_mirror import ImportScan
from sm_tools.shell.process import checked


def empty_lexicon(path: Path) -> None:
    path.mkdir(parents=True)
    _ = (path / "salt").write_text("fixture\n", encoding="utf-8")
    for name in ("addresses", "names", "codes", "fields", "routes"):
        (path / name).touch()


def test_mirror_rejects_a_visible_function_opening_with_a_single_routine(
    tmp_path: Path,
) -> None:
    lexicon = tmp_path / "lexicon"
    empty_lexicon(lexicon)
    spec = tmp_path / "spec.md"
    _ = spec.write_text(
        "### Turning\n$AA:9000\n### Walking\n### Waiting\n### Running\n",
        encoding="utf-8",
    )
    model = tmp_path / "model.rs"
    _ = model.write_text(
        "macro_rules! generate { () => { pub(crate) fn play() { /* Turning */ } } }",
        encoding="utf-8",
    )

    report, failed = run([
        "mirror",
        "--lexicon",
        str(lexicon),
        "--lexicon",
        str(tmp_path / "unused"),
        str(spec),
        "-",
        str(model),
    ])

    assert failed
    assert "entry-point 1" in report
    assert "1 of 1 tagged non-private functions" in report


def test_mirror_accepts_multiple_sources_and_private_functions(
    tmp_path: Path,
) -> None:
    lexicon = tmp_path / "lexicon"
    empty_lexicon(lexicon)
    spec = tmp_path / "spec.md"
    _ = spec.write_text(
        "### Turning\n$AA:9000 and $BB:9000\n### Rolling\n$AA:8000\n### Waiting\n\n### Walking\n",
        encoding="utf-8",
    )
    model = tmp_path / "model.rs"
    _ = model.write_text(
        "pub fn step() { /* Turning */ }\nfn private() { /* Rolling */ }",
        encoding="utf-8",
    )

    report, failed = run([
        "mirror",
        "--lexicon",
        str(lexicon),
        str(spec),
        "-",
        str(model),
    ])

    assert not failed
    assert "single-routine 1" in report
    assert "entry-point 0" in report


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


def test_import_compares_model_findings_against_the_export(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.chdir(tmp_path)
    lexicon = Path("tools/cleanroom/scan_lexicon")
    empty_lexicon(lexicon)
    inherited = ("old.rs", "pub fn inherited() { /* Turning */ }")
    introduced = ("new.rs", "pub fn introduced() { /* Turning */ }")
    request = ImportScan(
        "spec.md",
        "### Turning\n$AA:9000\n",
        "",
        (inherited,),
        (inherited, introduced),
    )

    output = checked(
        [sys.executable, "-I", "-m", "sm_tools.cleanroom.shell.import_mirror"],
        stdin=msgspec.json.encode(request),
    )

    assert msgspec.json.decode(output, type=list[tuple[str, str]]) == [
        (
            "new.rs",
            "introduced: opens with Turning, whose source is one routine",
        )
    ]
