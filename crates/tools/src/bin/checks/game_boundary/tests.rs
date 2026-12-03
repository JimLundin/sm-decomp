use super::*;

#[test]
fn a_decision_is_a_branch_a_loop_an_arm_or_a_comparison() {
    let text = r#"
fn step(x: u8, list: &[u8]) -> u8 {
    let kept: Vec<u8> = list.to_vec();
    if x >= 128 { return 0 }
    for item in list { let _ = item; }
    while false {}
    loop { break }
    let y = match x { 0 => 1, _ => 2 };
    let z = matches!(y, 1 | 2) && x != 3 && x == 4 && x <= 5;
    let mut s = 1; s >>= 1; s <<= 1;
    // if 7 >= 8 in a comment
    let t = "if 9 == 10";
    y
}
impl<T> Trait for Kind<T> where T: for<'a> Fn(&'a u8) {}
#[cfg(test)]
mod tests {
    fn a() { if true {} }
}
#[test]
fn b() { assert!(1 == 1); }
#[cfg(test)]
mod more;
fn after(a: u8, b: Option<Vec<u8>>) -> bool { a > 2 && b.is_some() || a < 1 }
fn wrapped(a: u8) -> bool {
    a.saturating_add(1)
        > 2
}
"#;
    assert_eq!(
        decisions(text),
        [4, 4, 5, 6, 7, 8, 8, 9, 9, 9, 9, 24, 24, 27]
    );
}

#[test]
fn the_platform_is_the_loader_the_loop_the_encoders_and_the_outputs() {
    for path in [
        "lib.rs",
        "content.rs",
        "content/rooms.rs",
        "frame.rs",
        "frame/bus.rs",
        "world.rs",
        "exact.rs",
        "exact/oam.rs",
        "commit.rs",
        "intent.rs",
        "state/video.rs",
        "state/video_flags.rs",
        "state/sram.rs",
    ] {
        assert!(platform(path), "{path}");
    }
    for path in [
        "production.rs",
        "production/played.rs",
        "production/world.rs",
        "state/owned.rs",
        "weapons_projectiles_bridge.rs",
        "exactly.rs",
        "framed.rs",
    ] {
        assert!(!platform(path), "{path}");
    }
}

fn found(entries: &[(&str, &[usize])]) -> BTreeMap<String, Vec<usize>> {
    entries
        .iter()
        .map(|(path, lines)| ((*path).to_owned(), lines.to_vec()))
        .collect()
}

fn baseline(entries: &[(&str, usize)]) -> Baseline {
    entries
        .iter()
        .map(|(path, decisions)| {
            (
                (*path).to_owned(),
                Entry {
                    decisions: *decisions,
                },
            )
        })
        .collect()
}

const PLAYED: &str = "crates/game/src/production/played.rs";
const NEW: &str = "crates/game/src/production/fade.rs";

#[test]
fn main_as_it_stands_passes() {
    let now = baseline(&[(PLAYED, 2)]);
    let none = BTreeSet::new();
    assert_eq!(
        findings(&found(&[(PLAYED, &[3, 9])]), &none, &now, Some(&now)),
        Vec::<String>::new()
    );
}

#[test]
fn a_new_module_outside_the_platform_fails() {
    let now = baseline(&[(PLAYED, 2)]);
    let none = BTreeSet::new();
    let out = findings(
        &found(&[(PLAYED, &[3, 9]), (NEW, &[])]),
        &none,
        &now,
        Some(&now),
    );
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(
        out.iter()
            .all(|f| f.contains(NEW) && f.contains("platform")),
        "{out:?}"
    );
}

#[test]
fn an_added_decision_fails_and_names_its_line() {
    let now = baseline(&[(PLAYED, 2)]);
    let added = BTreeSet::from([(PLAYED, 12)]);
    let out = findings(&found(&[(PLAYED, &[3, 9, 12])]), &added, &now, Some(&now));
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out.iter().all(|f| f.contains("lines 12")), "{out:?}");
}

#[test]
fn the_baseline_follows_the_code_and_only_shrinks() {
    let at_base = baseline(&[(PLAYED, 2)]);
    let none = BTreeSet::new();
    let fewer = findings(&found(&[(PLAYED, &[3])]), &none, &at_base, Some(&at_base));
    assert!(fewer.iter().all(|f| f.contains("lower it")), "{fewer:?}");
    let lowered = baseline(&[(PLAYED, 1)]);
    assert_eq!(
        findings(&found(&[(PLAYED, &[3])]), &none, &lowered, Some(&at_base)),
        Vec::<String>::new()
    );
    let gone = findings(&found(&[]), &none, &at_base, Some(&at_base));
    assert!(gone.iter().all(|f| f.contains("remove it")), "{gone:?}");
    let raised = baseline(&[(PLAYED, 3)]);
    let grown = findings(
        &found(&[(PLAYED, &[3, 9, 12])]),
        &none,
        &raised,
        Some(&at_base),
    );
    assert!(
        grown.iter().all(|f| f.contains("only shrinks")),
        "{grown:?}"
    );
    let added = baseline(&[(PLAYED, 2), (NEW, 0)]);
    let more = findings(
        &found(&[(PLAYED, &[3, 9]), (NEW, &[])]),
        &none,
        &added,
        Some(&at_base),
    );
    assert!(more.iter().all(|f| f.contains("baseline adds")), "{more:?}");
}

#[test]
fn the_written_baseline_counts_each_module_including_zero() {
    let text = written(&found(&[(PLAYED, &[3, 9]), (NEW, &[])]));
    assert_eq!(
        read_baseline(Some(&text)).unwrap(),
        baseline(&[(PLAYED, 2), (NEW, 0)])
    );
}

#[test]
fn only_the_base_s_ledger_may_carry_another_key() {
    let text = format!("[\"{PLAYED}\"]\ndecisions = 2\nleaks = [\"x\"]\n");
    assert!(read_baseline(Some(&text)).is_err());
    assert_eq!(read_landed(&text).unwrap(), baseline(&[(PLAYED, 2)]));
}
