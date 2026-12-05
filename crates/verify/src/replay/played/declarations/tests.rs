use super::{Admits, Listed};

const RUN: &str = r#"movie = "any"
[[run]]
row = "any-power-on"
start = 0
end = 2
held = 2
outcome = { status = "pass" }
seed_frame = 0
frames = [1, 2]
power_on = true
"#;

fn listed(admitted: &str) -> Result<Listed, String> {
    Listed::parse(&format!("{RUN}{admitted}"))
}

#[test]
fn an_admitted_item_names_its_issues() {
    let listed =
        listed("[[admitted]]\nkind = \"borrowed\"\nitem = \"lag\"\nissues = [1049]\n").unwrap();
    assert_eq!(
        listed.unowned(Admits::Borrowed, &["lag"]),
        Vec::<&str>::new()
    );
    assert_eq!(listed.unowned(Admits::SeedHeld, &["lag"]), ["lag"]);
    assert_eq!(listed.unowned(Admits::Borrowed, &["audio"]), ["audio"]);
}

#[test]
fn an_item_without_an_issue_is_refused() {
    let refused = listed("[[admitted]]\nkind = \"seed-held\"\nitem = \"lag\"\nissues = []\n");
    assert!(refused.is_err_and(|why| why.contains("names no issue")));
    let twice = "[[admitted]]\nkind = \"borrowed\"\nitem = \"lag\"\nissues = [1049]\n";
    assert!(listed(&format!("{twice}{twice}")).is_err_and(|why| why.contains("listed twice")));
}

#[test]
fn the_reviewed_items_each_name_an_issue() {
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    assert!(!Listed::read(root).unwrap().admitted.is_empty());
}
