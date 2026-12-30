use super::{Admits, Listed, PATH};

const RUN: &str = r#"movie = "any"
[[run]]
row = "any-power-on"
start = 0
end = 2
held = 2
outcome = { status = "pass" }
seed_frame = 0
frames = [1, 2]
origin = "power-on"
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
        Vec::<String>::new()
    );
    assert_eq!(listed.unowned(Admits::SeedHeld, &["lag"]), ["lag"]);
    assert_eq!(listed.unowned(Admits::Borrowed, &["audio"]), ["audio"]);
}

#[test]
fn an_item_without_an_issue_is_refused() {
    let refused = listed("[[admitted]]\nkind = \"seed-held\"\nitem = \"lag\"\nissues = []\n");
    assert_eq!(
        refused.err(),
        Some(format!("{PATH}: lag: an item names no issue"))
    );
    let twice = "[[admitted]]\nkind = \"borrowed\"\nitem = \"lag\"\nissues = [1049]\n";
    assert_eq!(
        listed(&format!("{twice}{twice}")).err(),
        Some(format!("{PATH}: lag: listed twice"))
    );
}

#[test]
fn the_reviewed_items_each_name_an_issue() {
    let repository = super::super::test_repository_root();
    let root = repository.as_path();
    assert_ne!(
        Listed::read(root).unwrap().admitted.len(),
        0,
        "Listed::read(root).unwrap().admitted must not be empty"
    );
}

#[test]
fn a_masked_item_names_an_issue_or_a_domain_tag() {
    let tagged = "[[admitted]]\nkind = \"masked\"\nitem = \"OAM\"\ntags = [\"E1\"]\n";
    assert_eq!(
        listed(tagged).unwrap().unowned(Admits::Masked, &["OAM"]),
        Vec::<String>::new()
    );
    let both =
        "[[admitted]]\nkind = \"masked\"\nitem = \"OAM\"\ntags = [\"E1\"]\nissues = [1049]\n";
    assert_eq!(
        listed(both).unwrap().unowned(Admits::Masked, &["OAM"]),
        Vec::<String>::new()
    );
    let neither = listed("[[admitted]]\nkind = \"masked\"\nitem = \"OAM\"\n");
    assert_eq!(
        neither.err(),
        Some(format!(
            "{PATH}: OAM: a masked item names no issue and no domain tag"
        ))
    );
    let malformed = listed("[[admitted]]\nkind = \"masked\"\nitem = \"OAM\"\ntags = [\"oam\"]\n");
    assert_eq!(
        malformed.err(),
        Some(format!("{PATH}: OAM: a tag is not a domain tag such as E1"))
    );
    let borrowed_tag = listed(
        "[[admitted]]\nkind = \"borrowed\"\nitem = \"lag\"\nissues = [1049]\ntags = [\"T1\"]\n",
    );
    assert_eq!(
        borrowed_tag.err(),
        Some(format!(
            "{PATH}: lag: only a masked item may name a domain tag"
        ))
    );
}
