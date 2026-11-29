use std::path::Path;

use super::{
    DEFAULT_ALLOW, DEFAULT_LEXICON, directory_entries, files, options, run_lexicon, run_scan, scan,
    source_text,
};
use crate::lexicon::Lexicon;
use crate::scan::{Allow, Class};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

fn findings(name: &str, src: &str) -> Vec<Class> {
    let lex = Lexicon::load(&root().join(DEFAULT_LEXICON)).unwrap();
    let allow = Allow::parse(&std::fs::read_to_string(root().join(DEFAULT_ALLOW)).unwrap());
    let mut out = Vec::new();
    scan::file(&lex, &allow, name, src, &mut out);
    out.into_iter().map(|f| f.class).collect()
}

#[test]
fn clean_fixtures_pass() {
    let mut list = Vec::new();
    files(&root().join("tools/cleanroom/scan_fixtures"), &mut list).unwrap();
    assert_eq!(list.len(), 3);
    for file in list {
        let src = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            findings(&file.display().to_string(), &src),
            [],
            "{}",
            file.display()
        );
    }
}

#[test]
fn a_compound_identifier_of_the_originals_words_still_hits() {
    for src in [
        "let new_pressed_input = 0;",
        "struct NewPressedInput;",
        "struct PaletteColours;",
    ] {
        assert_eq!(findings("x.rs", src), [Class::Name], "{src}");
    }
    assert_eq!(findings("x.md", "the `NewPressedInput`"), [Class::Name]);
}

#[test]
fn address_forms_are_caught() {
    let classes = findings(
        "x.md",
        "Source::bank(0x12, 0x3456), $12:3456, $3456, bank $12",
    );
    let forms = classes.iter().filter(|c| **c == Class::AddressForm).count();
    assert_eq!(forms, 5);
}

#[test]
fn absolute_identity_calls_pass_name_scanning() {
    for src in [
        "::core::ptr::eq(left, right)",
        "assert!(::core::ptr::eq(left, right));",
        "fn same() { return ::core::ptr::eq(left, right); }",
        "::\ncore\n::\nptr\n::\neq\n(left, right)",
        "::core /* ptr */ ::ptr::eq(left, right)",
    ] {
        let expected = usize::from(src.contains("/* ptr */"));
        assert_eq!(
            findings("x.rs", src)
                .iter()
                .filter(|c| **c == Class::Name)
                .count(),
            expected,
            "{src}"
        );
    }
}

#[test]
fn identity_name_exception_requires_exact_absolute_code_call() {
    for src in [
        "ptr::eq(left, right)",
        "use core::ptr; ptr::eq(left, right)",
        "mod core {} core::ptr::eq(left, right)",
        "mod ptr {} ptr::eq(left, right)",
        "foo::core::ptr::eq(left, right)",
        "crate::core::ptr::eq(left, right)",
        "::other::ptr::eq(left, right)",
        "::core::other::ptr::eq(left, right)",
        "::std::ptr::eq(left, right)",
        "::Core::ptr::eq(left, right)",
        "::core::ptr::equal(left, right)",
        "::core::ptr::eq::other(left, right)",
        "::core::ptr::eq",
        "foo:::core::ptr::eq(left, right)",
        ":::core::ptr::eq(left, right)",
        "foo.::core::ptr::eq(left, right)",
        "r#core::ptr::eq(left, right)",
        "::r#core::ptr::eq(left, right)",
        "::core::ptr::eq(left, right); let ptr = left;",
        "::core::ptr::eq(left, right); // ptr",
        "::core::ptr::eq(left, right); /* ptr */",
        "// ::core::ptr::eq(left, right)",
        "/* ::core::ptr::eq(left, right) */",
        "let text = \"::core::ptr::eq(left, right)\";",
        "let text = r#\"::core::ptr::eq(left, right)\"#;",
        "ptr",
        "OriginalPtr",
    ] {
        assert!(findings("x.rs", src).contains(&Class::Name), "{src}");
    }
    assert!(findings("x.md", "::core::ptr::eq(left, right)").contains(&Class::Name));
}

#[test]
fn identity_masking_preserves_utf8_offsets_and_finding_lines() {
    let mut lex = Lexicon::default();
    lex.names.insert(crate::salted::hash(&lex.salt, "u:ptr"));
    let src =
        "// café\n::core::ptr::eq(left, right);\n// naïve\n::\ncore::ptr::eq(left, right);\nptr\n";
    let mut out = Vec::new();
    scan::file(&lex, &Allow::parse(""), "x.rs", src, &mut out);
    assert_eq!(
        out.into_iter()
            .map(|f| (f.line, f.class))
            .collect::<Vec<_>>(),
        [(6, Class::Name)]
    );
}

#[test]
fn identity_calls_preserve_adjacent_other_checks() {
    let call = "::core::ptr::eq(left, right); ";
    for (leak, class) in [
        ("Source::bank(0x12, 0x3456)", Class::AddressForm),
        ("read the bank logs", Class::Route),
    ] {
        let alone = findings("x.rs", leak);
        assert!(alone.contains(&class));
        assert_eq!(findings("x.rs", &format!("{call}{leak}")), alone);
    }
    // This file's real name checks remain active even alongside an exempt span.
    assert_eq!(findings("x.rs", &format!("{call}ptr")), [Class::Name]);
}

#[test]
fn routes_are_caught() {
    assert_eq!(findings("x.md", "read the bank logs"), [Class::Route]);
}

#[test]
fn acquisition_errors_cannot_certify_clean_inputs() {
    let missing = root().join("missing-scanner-input.rs");
    assert!(files(&missing, &mut Vec::new()).is_err());
    let entries = [
        Ok(missing),
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
    ];
    assert!(directory_entries(entries.into_iter()).is_err());
    for explicit in [false, true] {
        assert!(
            source_text(
                Path::new("input.bin"),
                explicit,
                Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
            )
            .is_err()
        );
    }
}

#[test]
fn binary_exclusion_is_only_for_discovered_non_source_members() {
    assert_eq!(
        source_text(Path::new("asset.bin"), false, Ok(vec![255])).unwrap(),
        None
    );
    assert!(source_text(Path::new("asset.bin"), true, Ok(vec![255])).is_err());
    for name in ["input.rs", "input.md", "input.toml"] {
        assert!(source_text(Path::new(name), false, Ok(vec![255])).is_err());
    }
    let text = source_text(
        Path::new("input.md"),
        false,
        Ok(b"read the bank logs".to_vec()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(findings("input.md", &text), [Class::Route]);
}

#[test]
fn discovered_source_extensions_are_case_insensitive() {
    for name in ["input.RS", "input.Md", "input.ToMl"] {
        assert!(source_text(Path::new(name), false, Ok(vec![255])).is_err());
    }
}

#[test]
fn options_require_operands() {
    for args in [
        vec!["--lexicon"],
        vec!["--allow", "--lexicon"],
        vec!["input.md", "--allow"],
        vec!["--unknown", "value"],
    ] {
        let args: Vec<String> = args.into_iter().map(str::to_owned).collect();
        assert!(options(&args, &["--lexicon", "--allow"]).is_err());
    }
    for args in [
        vec!["logs"],
        vec!["logs", "--", "words"],
        vec!["--", "words", "routes", "more"],
    ] {
        let args: Vec<String> = args.into_iter().map(str::to_owned).collect();
        assert!(run_lexicon(&args).is_err());
    }
}

#[test]
fn an_explicit_missing_input_fails_the_command() {
    let args = [
        "--lexicon".to_owned(),
        root().join(DEFAULT_LEXICON).display().to_string(),
        "--allow".to_owned(),
        root().join(DEFAULT_ALLOW).display().to_string(),
        root()
            .join("missing-scanner-input.rs")
            .display()
            .to_string(),
    ];
    assert!(run_scan(&args).is_err());
}
