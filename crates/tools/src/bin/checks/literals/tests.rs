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
impl Pinned for P { const SHAPE: u64 = 0x9BB6_E1C1_0FE4_AE6A; }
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
            (21, item("fn after"), item("77")),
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
        findings(&now, &added, &baseline, Some(&baseline)),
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
        findings(&now, &BTreeSet::new(), &grown, Some(&at_base)),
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
        findings(&now, &BTreeSet::new(), &at_base, Some(&at_base)),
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
