use super::{Class, added, file};
use crate::routes::PLAIN_ROUTES;
use crate::{lexicon::Lexicon, salted};

fn repo_lexicon() -> Lexicon {
    Lexicon::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/cleanroom/scan_lexicon"),
    )
    .unwrap()
}

#[test]
fn every_route_is_found_by_the_lexicons_hash() {
    let lex = repo_lexicon();
    assert_eq!(PLAIN_ROUTES.len(), lex.routes.len());
    for (plain, (len, hash)) in PLAIN_ROUTES.iter().zip(&lex.routes) {
        assert_eq!((plain.len(), salted::hash(&lex.salt, plain)), (*len, *hash));
        let mut out = Vec::new();
        let line = format!("Ünïcode first: see {}.", plain.to_uppercase());
        file(&lex, "x.md", &line, &mut out);
        assert_eq!(
            out.iter()
                .map(|f| (f.class, f.detail.as_str()))
                .collect::<Vec<_>>(),
            [(Class::Route, *plain)]
        );
    }
}

fn known(address: &str) -> Lexicon {
    let mut lex = Lexicon::default();
    lex.addresses
        .insert(salted::hash(&lex.salt, &format!("w:{address}")));
    lex
}

#[test]
fn only_a_hit_the_start_did_not_hold_is_added() {
    let lex = known("AB12");
    let start = "fn a() {}\n0xAB12\n";
    assert!(added(&lex, "x.rs", Some(start), "fn b() {}\n\n0xAB12\n").is_empty());
    let grown = added(&lex, "x.rs", Some(start), "0xAB12\n0xAB12\n");
    assert_eq!(
        grown.iter().map(|f| f.class).collect::<Vec<_>>(),
        [Class::AddressKnown]
    );
    assert_eq!(added(&lex, "x.rs", None, "0xAB12\n").len(), 1);
}

#[test]
fn a_known_address_is_found_in_each_spelling_and_an_unknown_one_is_not() {
    let lex = known("AB12");
    let scan = |src: &str| {
        let mut out = Vec::new();
        file(&lex, "x.rs", src, &mut out);
        out.into_iter()
            .map(|f| (f.line, f.class))
            .collect::<Vec<_>>()
    };
    for src in ["0xAB12", "0xab12", "AB12", "7EAB12"] {
        assert_eq!(scan(src), [(1, Class::AddressKnown)], "{src}");
    }
    for src in ["0xAB13", "ab12_x", "x.AB12", "AB120"] {
        assert_eq!(scan(src), [], "{src}");
    }
}
