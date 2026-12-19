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
        Vec::<&str>::new()
    );
    assert_eq!(listed.unowned(Admits::SeedHeld, &["lag"]), ["lag"]);
    assert_eq!(listed.unowned(Admits::Borrowed, &["audio"]), ["audio"]);
}

#[test]
fn an_item_without_an_issue_is_refused() {
    let refused = listed("[[admitted]]\nkind = \"seed-held\"\nitem = \"lag\"\nissues = []\n");
    assert!(matches!(refused, Err(why) if why.contains("names no issue")));
    let twice = "[[admitted]]\nkind = \"borrowed\"\nitem = \"lag\"\nissues = [1049]\n";
    assert!(matches!(listed(&format!("{twice}{twice}")), Err(why) if why.contains("listed twice")));
}

#[test]
fn the_reviewed_items_each_name_an_issue() {
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    assert!(!Listed::read(root).unwrap().admitted.is_empty());
}

#[test]
fn a_masked_item_names_an_issue_or_a_domain_tag() {
    let tagged = "[[admitted]]\nkind = \"masked\"\nitem = \"OAM\"\ntags = [\"E1\"]\n";
    assert_eq!(
        listed(tagged).unwrap().unowned(Admits::Masked, &["OAM"]),
        Vec::<&str>::new()
    );
    let both =
        "[[admitted]]\nkind = \"masked\"\nitem = \"OAM\"\ntags = [\"E1\"]\nissues = [1049]\n";
    assert!(listed(both).is_ok());
    let neither = listed("[[admitted]]\nkind = \"masked\"\nitem = \"OAM\"\n");
    assert!(matches!(neither, Err(why) if why.contains("no issue and no domain tag")));
    let malformed = listed("[[admitted]]\nkind = \"masked\"\nitem = \"OAM\"\ntags = [\"oam\"]\n");
    assert!(matches!(malformed, Err(why) if why.contains("not a domain tag")));
    let borrowed_tag = listed(
        "[[admitted]]\nkind = \"borrowed\"\nitem = \"lag\"\nissues = [1049]\ntags = [\"T1\"]\n",
    );
    assert!(matches!(borrowed_tag, Err(why) if why.contains("only a masked item")));
}
