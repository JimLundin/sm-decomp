use super::*;

#[test]
fn a_patch_gives_its_added_lines_numbered_in_the_new_file() {
    let patch = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n\
                     @@ -3 +3,2 @@ fn a() {\n-old\n+new\n++++ looks like a header\n\
                     diff --git a/gone.rs b/gone.rs\n--- a/gone.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-x\n\
                     diff --git a/b.rs b/b.rs\nnew file mode 100644\n--- /dev/null\n+++ b/b.rs\n\
                     @@ -0,0 +1 @@\n+first\n\\ No newline at end of file\n";
    let added = parse_diff(patch);
    let shown: Vec<_> = added
        .iter()
        .map(|a| (a.path.as_str(), a.line, a.text.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("a.rs", 3, "new"),
            ("a.rs", 4, "+++ looks like a header"),
            ("b.rs", 1, "first"),
        ]
    );
}

#[test]
fn test_files_are_named_tests_or_end_in_tests_or_sit_under_a_tests_directory() {
    assert!(test_file("crates/game/src/production/played/tests.rs"));
    assert!(test_file("crates/game/src/production/tests/weapons.rs"));
    assert!(test_file(
        "crates/game/src/production/played/samus/getaway_tests.rs"
    ));
    assert!(!test_file("crates/game/src/production/played/contests.rs"));
}
