use super::*;

const REFUSAL: &str = "import: 3 commits\n\
        scan: crates/clean/demo/src/lib.rs:12: routine: InventedWordOne\n\
        scan: crates/clean/demo/src/lib.rs:40: address: InventedWordTwo\n\
        scan: crates/clean/demo/src/state.rs:7: routine: InventedWordThree\n\
        the clean-room scan finds 3 hits the export's start doesn't hold; nothing applied";

#[test]
fn the_brief_drops_what_the_name_scan_found() {
    let text = brief("demo", "abc1234", "def5678", REFUSAL);
    for word in ["InventedWordOne", "InventedWordTwo", "InventedWordThree"] {
        assert!(!text.contains(word), "{word} is in the brief:\n{text}");
    }
    assert!(text.contains("- scan: crates/clean/demo/src/lib.rs:12: routine\n"));
    assert!(text.contains("- crates/clean/demo/src/lib.rs: 2\n"));
    assert!(text.contains("- crates/clean/demo/src/state.rs: 1\n"));
}

#[test]
fn other_findings_stay_as_the_import_reported_them() {
    let refusal = "refused 1a2b3c4 a subject: build.rs is not the manifest or a Rust source \
                       under src/ or tests/\na commit reaches outside the clean crates; nothing \
                       applied";
    let text = brief("demo", "abc1234", "def5678", refusal);
    assert!(text.contains(
        "- refused 1a2b3c4 a subject: build.rs is not the manifest or a Rust source under \
             src/ or tests/\n"
    ));
    assert!(text.contains("cargo cleanroom run demo <this file>"));
}

#[test]
fn a_scan_line_it_cannot_read_names_no_detail() {
    let text = brief("demo", "a", "b", "scan: garbled InventedWordFour");
    assert!(!text.contains("InventedWordFour"));
    assert!(text.contains("- scan: a clean-room scan hit\n"));
}
