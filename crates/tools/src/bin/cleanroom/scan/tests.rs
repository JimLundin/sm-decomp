use super::{Allow, Class, added, file};
use crate::routes::PLAIN_ROUTES;
use crate::{lexicon::Lexicon, salted, text};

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
        file(&lex, &Allow::parse(""), "x.md", &line, &mut out);
        assert_eq!(
            out.iter()
                .map(|f| (f.class, f.detail.as_str()))
                .collect::<Vec<_>>(),
            [(Class::Route, *plain)]
        );
    }
}

#[test]
fn only_a_hit_the_start_did_not_hold_is_added() {
    let mut lex = Lexicon::default();
    lex.names.insert(salted::hash(&lex.salt, "u:ptr"));
    let allow = Allow::parse("");
    let start = "fn a() {}\nptr\n";
    assert!(added(&lex, &allow, "x.rs", Some(start), "fn b() {}\n\nptr\n").is_empty());
    let grown = added(&lex, &allow, "x.rs", Some(start), "ptr\nptr\n");
    assert_eq!(
        grown.iter().map(|f| f.class).collect::<Vec<_>>(),
        [Class::Name]
    );
    assert_eq!(added(&lex, &allow, "x.rs", None, "ptr\n").len(), 1);
}

#[test]
fn identity_exception_preserves_known_addresses_and_shapes() {
    // All lexicon entries here are invented checker witnesses.
    let mut lex = Lexicon::default();
    lex.addresses.insert(salted::hash(&lex.salt, "w:AB12"));
    lex.fields
        .insert(salted::hash(&lex.salt, "f:Example.payload"));
    lex.codes.insert(
        0,
        ["Alpha", "Bravo", "Charlie"]
            .into_iter()
            .zip(0..)
            .map(|(name, code)| (salted::hash(&lex.salt, &text::normalise(name)), code))
            .collect(),
    );
    let leak = "0xAB12; struct Example { payload: u16 } enum Kind { Alpha, Bravo, Charlie }";
    let scan = |src: &str| {
        let mut out = Vec::new();
        file(&lex, &Allow::parse(""), "x.rs", src, &mut out);
        out.into_iter()
            .map(|f| (f.line, f.class))
            .collect::<Vec<_>>()
    };
    let expected = [
        (1, Class::AddressKnown),
        (1, Class::RamField),
        (1, Class::EnumOrder),
    ];
    assert_eq!(scan(leak), expected);
    assert_eq!(scan(&format!("::core::ptr::eq(a, b); {leak}")), expected);
}

/// The lines of `src`, scanned as `path`, with a name finding, against an invented lexicon of
/// the names "non zero" and "read wait".
fn name_lines(path: &str, src: &str) -> Vec<usize> {
    let mut lex = Lexicon::default();
    for name in ["non zero", "read wait"] {
        lex.names.insert(salted::hash(
            &lex.salt,
            &format!("n:{}", text::normalise(name)),
        ));
    }
    let mut out = Vec::new();
    file(&lex, &Allow::parse(""), path, src, &mut out);
    out.into_iter()
        .filter(|f| f.class == Class::Name)
        .map(|f| f.line)
        .collect()
}

#[test]
fn non_zero_integers_written_under_num_are_not_the_phrase() {
    let none = Vec::<usize>::new();
    let src = "use core::num;\nstruct Wait(num::NonZeroU16);\nfn f(n: num::NonZeroU8) {}";
    assert_eq!(name_lines("x.rs", src), none);
    assert_eq!(
        name_lines("x.rs", "struct Wait(core::num::NonZeroU16);"),
        none
    );
    assert_eq!(
        name_lines("x.rs", "struct Wait(::std::num::NonZeroU32);"),
        none
    );
}

#[test]
fn every_other_spelling_is_still_the_phrase() {
    for src in [
        // Bare, even when imported: the import itself is under `num::`, the use isn't.
        "use core::num::NonZeroU16;\nstruct Wait(NonZeroU16);",
        // The file's own names.
        "enum Wait { NonZero, Zero }",
        "enum Wait { NonZeroU16 }",
        "struct NonZero;",
        "type NonZeroU8 = u8;",
        "let r#NonZero = 1;",
        "struct S { NonZeroU8: u8 }",
        // Macros that declare an item spelled only `num::NonZeroU16` in the source.
        "macro_rules! decl { ($m:ident :: $n:ident) => { pub struct $n(pub u16); } }\n\
             pub mod num { decl!(num::NonZeroU16); }\nfn f(x: num::NonZeroU16) {}",
        "macro_rules! decl { (core::num::$n:ident) => { pub enum $n { A } } }\n\
             pub mod num { decl!(core::num::NonZeroU16); }\nfn f() { let _ = num::NonZeroU16::A; }",
        "macro_rules! decl { (num::$n:ident) => { pub struct $n; } }\n\
             macro_rules! get { (num::$n:ident) => { $n } }\n\
             decl!(num::NonZeroU16);\nfn g() -> get!(num::NonZeroU16) { todo!() }",
        // A module of the file's own named `num`: its declaration still scans.
        "mod num { pub struct NonZeroU16; }\nfn f(_: num::NonZeroU16) {}",
        // Comments and strings, even written under `num::`.
        "/// The `NonZero` gate, a num::NonZeroU16.",
        "let s = \"num::NonZeroU16\";",
    ] {
        assert_ne!(name_lines("x.rs", src), Vec::<usize>::new(), "{src} passed");
    }
    assert_ne!(
        name_lines(
            "brief.md",
            "The `NonZero` routine, a `core::num::NonZeroU16`."
        ),
        Vec::<usize>::new()
    );
}

/// The name findings of `src`, scanned as `path` with no allow list, against an invented
/// lexicon holding `names`.
fn name_hits(names: &[&str], path: &str, src: &str) -> Vec<String> {
    let mut lex = Lexicon::default();
    for name in names {
        for gram in text::name_ngrams(name) {
            lex.names
                .insert(salted::hash(&lex.salt, &format!("n:{gram}")));
        }
    }
    let mut out = Vec::new();
    file(&lex, &Allow::parse(""), path, src, &mut out);
    out.into_iter()
        .filter(|f| f.class == Class::Name)
        .map(|f| f.detail)
        .collect()
}

#[test]
fn a_pair_never_crosses_a_dropped_word_a_path_or_a_token() {
    let none = Vec::<String>::new();
    for (name, path, src) in [
        // A variable, a dropped "in", then a module path.
        (
            "pressed input",
            "x.rs",
            "for &pressed in input::finished_frames(&end) {}",
        ),
        // Stopwords between distant words.
        ("gives frame", "x.md", "the push gives her this frame"),
        ("row origin", "x.md", "The row its origin would be at."),
        ("drawing no", "x.md", "drawing with no pieces"),
        ("beam no", "x.md", "no item, no beam and no part"),
        ("not drawn", "x.md", "whether or not it is drawn"),
        ("through door", "x.md", "through a door's passage"),
        ("times frame", "x.md", "How many times a frame draws"),
        ("number times", "x.md", "the random number 0 or 1 times"),
        // Prose pairs with nothing between them.
        ("rows up", "x.md", "that piece 512 rows up"),
        ("set palette", "x.md", "colour sets palettes"),
        ("newly pressed", "x.md", "a button newly pressed"),
        // A path's separator ends a run of three.
        ("new pressed input", "x.md", "new/pressed input"),
    ] {
        assert_eq!(name_hits(&[name], path, src), none, "{name}: {src}");
    }
}

#[test]
fn a_compound_identifier_and_a_prose_run_of_three_still_hit() {
    for (name, path, src, hit) in [
        (
            "new pressed input",
            "x.rs",
            "let new_pressed_input = 0;",
            "new press input",
        ),
        (
            "new pressed input",
            "x.md",
            "`NewPressedInput`",
            "new press input",
        ),
        (
            "pressed input",
            "x.rs",
            "let pressed_input = 0;",
            "press input",
        ),
        (
            "standing facing",
            "x.rs",
            "fn standing_facing() {}",
            "stand facing",
        ),
        (
            "new pressed input",
            "x.md",
            "the new pressed input",
            "new press input",
        ),
        (
            "door open flag",
            "x.rs",
            "// a door open flag",
            "door open flag",
        ),
    ] {
        assert_eq!(name_hits(&[name], path, src), [hit], "{name}: {src}");
    }
}
