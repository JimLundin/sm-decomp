from sm_tools.cleanroom.core.refusal import brief

REFUSAL = (
    "import: 3 commits\nscan: crates/clean/demo/src/lib.rs:12: routine: InventedWordOne\nscan: crates/clean/demo/src/lib.rs:40: address: InventedWordTwo\nscan: crates/clean/demo/src/state.rs:7: routine: InventedWordThree\n"
    "the clean-room scan finds 3 hits the export's start doesn't hold; nothing applied"
)


def test_the_brief_drops_what_the_name_scan_found() -> None:
    text = brief(
        "demo", export_commit="abc1234", head="def5678", refused=REFUSAL
    )
    for word in ("InventedWordOne", "InventedWordTwo", "InventedWordThree"):
        assert word not in text
    assert "- scan: crates/clean/demo/src/lib.rs:12: routine\n" in text
    assert "- crates/clean/demo/src/lib.rs: 2\n" in text
    assert "- crates/clean/demo/src/state.rs: 1\n" in text


def test_other_findings_stay_as_the_import_reported_them() -> None:
    refusal = "refused 1a2b3c4 a subject: build.rs is not the manifest or a Rust source under src/ or tests/\na commit reaches outside the clean crates; nothing applied"
    text = brief(
        "demo", export_commit="abc1234", head="def5678", refused=refusal
    )
    assert (
        "- refused 1a2b3c4 a subject: build.rs is not the manifest or a Rust source under src/ or tests/\n"
    ) in text
    assert "cleanroom run demo <this file>" in text


def test_a_scan_line_it_cannot_read_names_no_detail() -> None:
    text = brief(
        "demo",
        export_commit="a",
        head="b",
        refused="scan: garbled InventedWordFour",
    )
    assert "InventedWordFour" not in text
    assert "- scan: a clean-room scan hit\n" in text
