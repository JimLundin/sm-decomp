use super::*;

fn shown(text: &str) -> Vec<(usize, String, String)> {
    literals(text)
        .into_iter()
        .map(|l| (l.line, l.item, l.spelling))
        .collect()
}

#[test]
fn each_literal_is_named_by_its_items_and_test_code_zero_and_one_are_left_out() {
    let text = r#"
impl Arrival {
    const MUSIC_WAITS: u8 = 20;
    pub const fn step(self, x: &'static str) -> [u8; 4] {
        let s = "7 in a string"; let r = br"8 raw"; let c = '9'; let b = b'\x0A';
        // 10 in a comment
        /* 11 /* nested */ 12 */
        let t = self.0 + 1 + 0u8 + 1_u16 + 0x01;
        for i in 0..32 { t = t.max(2.5) }
    }
}
const LAYOUT: [[u8; 2]; 2] = [[3, 4], [5, 6]];
#[cfg(test)]
mod tests {
    #[test]
    fn a() { assert_eq!(f(), 99); }
}
#[cfg(test)]
mod more;
fn after() { let x = 77; }
"#;
    let item = |s: &str| s.to_owned();
    assert_eq!(
        shown(text),
        [
            (3, item("impl Arrival::const MUSIC_WAITS"), item("20")),
            (4, item("impl Arrival::fn step"), item("4")),
            (8, item("impl Arrival::fn step"), item("0x01")),
            (9, item("impl Arrival::fn step"), item("32")),
            (9, item("impl Arrival::fn step"), item("2.5")),
            (12, item("const LAYOUT"), item("2")),
            (12, item("const LAYOUT"), item("2")),
            (12, item("const LAYOUT"), item("3")),
            (12, item("const LAYOUT"), item("4")),
            (12, item("const LAYOUT"), item("5")),
            (12, item("const LAYOUT"), item("6")),
            (20, item("fn after"), item("77")),
        ]
    );
}

fn found(entries: &[(&str, &str, &str, &[usize])]) -> Found {
    entries
        .iter()
        .map(|(p, i, s, lines)| {
            (
                ((*p).to_owned(), (*i).to_owned(), (*s).to_owned()),
                lines.to_vec(),
            )
        })
        .collect()
}

#[test]
fn a_new_literal_fails_on_its_added_line_and_the_baseline_holds_the_rest() {
    let now = found(&[
        ("a.rs", "fn a", "20", &[3, 9]),
        ("a.rs", "fn b", "7", &[12]),
    ]);
    let baseline = read_baseline(Some(&written(&found(&[
        ("a.rs", "fn a", "20", &[3]),
        ("a.rs", "fn b", "7", &[2]),
    ]))))
    .unwrap();
    let added = BTreeSet::from([("a.rs", 9), ("a.rs", 12)]);
    assert_eq!(
        findings(&now, &added, &baseline, &baseline),
        [format!(
            "literal: a.rs:9: `20` in `fn a` is new behaviour: {MOVE}. If the line only \
                 moved, {REWRITE}"
        )]
    );
}

#[test]
fn the_baseline_lowers_with_the_code_and_never_grows() {
    let now = found(&[("a.rs", "fn a", "20", &[3])]);
    let grown = read_baseline(Some(&written(&found(&[
        ("a.rs", "fn a", "20", &[3]),
        ("a.rs", "fn c", "5", &[1]),
    ]))))
    .unwrap();
    let at_base = read_baseline(Some(&written(&found(&[("a.rs", "fn a", "20", &[3])])))).unwrap();
    assert_eq!(
        findings(&now, &BTreeSet::new(), &grown, &at_base),
        [
            format!(
                "literal baseline: a.rs: `fn c` holds 0 `5` and the baseline lists 1: lower \
                     it; {REWRITE}"
            ),
            format!(
                "literal baseline: lists `5` 1 times, 0 at the base: the baseline only \
                     shrinks; {MOVE}"
            ),
        ]
    );
    assert_eq!(
        findings(&now, &BTreeSet::new(), &at_base, &at_base),
        Vec::<String>::new()
    );
}

#[test]
fn a_raw_string_ends_at_its_own_hashes() {
    assert_eq!(
        shown("const A: u8 = { r##\"5 \"# 6\"##; 7 };"),
        [(1, "const A".to_owned(), "7".to_owned())]
    );
}

#[test]
fn only_production_test_files_are_left_out() {
    assert!(test_file("crates/game/src/production/played/tests.rs"));
    assert!(test_file("crates/game/src/production/tests/weapons.rs"));
    assert!(!test_file("crates/game/src/production/played/contests.rs"));
}

#[test]
fn the_literal_scope_includes_outer_bridges_and_leaves_out_encoding_and_state() {
    for path in [
        "crates/game/src/samus_appearance_bridge/import.rs",
        "crates/game/src/weapons_projectiles_bridge.rs",
        "crates/game/src/production.rs",
        "crates/game/src/exact_adapter.rs",
    ] {
        assert!(covered(path), "{path}");
    }
    for path in [
        "crates/game/src/exact.rs",
        "crates/game/src/exact/tilemap.rs",
        "crates/game/src/state.rs",
        "crates/game/src/state/video.rs",
        "crates/game/src/samus_appearance_bridge/tests.rs",
        "crates/game/src/samus_appearance_bridge/tests/clips.rs",
    ] {
        assert!(!covered(path), "{path}");
    }
}

fn git(root: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {:?}", output.stderr);
}

#[test]
fn an_added_bridge_literal_fails_even_after_rewriting_the_baseline() {
    let root = std::env::temp_dir().join(format!("game-literals-{}", std::process::id()));
    let bridge = root.join("crates/game/src/samus_appearance_bridge/import.rs");
    fs::create_dir_all(bridge.parent().unwrap()).unwrap();
    fs::create_dir_all(root.join(BASELINE).parent().unwrap()).unwrap();
    git(&root, &["init", "-q"]);
    fs::write(&bridge, "const BRANCH_SPIN: usize = 0x01;\n").unwrap();
    fs::write(root.join(BASELINE), "").unwrap();
    git(&root, &["add", "."]);
    git(
        &root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "Base",
        ],
    );

    write(&root).unwrap();
    assert_eq!(run(&root, "HEAD").unwrap(), Vec::<String>::new());

    fs::write(
        &bridge,
        "const BRANCH_SPIN: usize = 0x01;\nconst BRANCH_SCREW_ATTACK: usize = 0x15;\n",
    )
    .unwrap();
    assert_eq!(run(&root, "HEAD").unwrap().len(), 1);
    write(&root).unwrap();
    assert_eq!(run(&root, "HEAD").unwrap().len(), 1);

    fs::write(&bridge, "").unwrap();
    assert_ne!(run(&root, "HEAD").unwrap(), Vec::<String>::new());
    write(&root).unwrap();
    assert_eq!(run(&root, "HEAD").unwrap(), Vec::<String>::new());
    fs::remove_dir_all(&root).unwrap();
}
