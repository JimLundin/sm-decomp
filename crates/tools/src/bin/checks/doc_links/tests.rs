use super::*;

#[test]
fn links_are_read_as_the_relative_target_and_its_anchor() {
    assert_eq!(
        links("[a](b.md) [c](d.md#e-f) [g](https://x) [h](has space.md) [i](#j)"),
        ["b.md", "d.md#e-f", "https://x", "#j"]
    );
}

#[test]
fn a_heading_anchor_drops_punctuation_and_joins_words_with_dashes() {
    assert_eq!(
        anchors("# A1: B's `c`\n####### Seven\n## Two_words - here\n"),
        ["a1-bs-c", "two_words---here"]
    );
}

#[test]
fn a_missing_file_or_heading_is_broken() {
    let root = std::env::temp_dir().join(format!("doc-links-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.md"), "# Here\n").unwrap();
    assert!(!broken(&root, "a.md", "#here"));
    assert!(broken(&root, "a.md", "#there"));
    assert!(broken(&root, "a.md", "b.md"));
    fs::remove_dir_all(&root).unwrap();
}
