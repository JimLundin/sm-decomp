use std::path::Path;

use super::{DEFAULT_LEXICON, directory_entries, files, options, run_scan, scan, source_text};
use crate::lexicon::Lexicon;
use crate::scan::Class;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

fn findings(name: &str, src: &str) -> Vec<Class> {
    let lex = Lexicon::load(&root().join(DEFAULT_LEXICON)).unwrap();
    let mut out = Vec::new();
    scan::file(&lex, name, src, &mut out);
    out.into_iter().map(|f| f.class).collect()
}

#[test]
fn clean_fixtures_pass() {
    let mut list = Vec::new();
    files(&root().join("tools/cleanroom/scan_fixtures"), &mut list).unwrap();
    assert_eq!(list.len(), 2);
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
fn address_forms_are_caught() {
    let classes = findings(
        "x.md",
        "Source::bank(0x12, 0x3456), $12:3456, $3456, bank $12",
    );
    let forms = classes.iter().filter(|c| **c == Class::AddressForm).count();
    assert_eq!(forms, 5);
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
        vec!["input.md", "--lexicon"],
        vec!["--allow", "value"],
        vec!["--unknown", "value"],
    ] {
        let args: Vec<String> = args.into_iter().map(str::to_owned).collect();
        assert!(options(&args, &["--lexicon"]).is_err());
    }
}

#[test]
fn an_explicit_missing_input_fails_the_command() {
    let args = [
        "--lexicon".to_owned(),
        root().join(DEFAULT_LEXICON).display().to_string(),
        root()
            .join("missing-scanner-input.rs")
            .display()
            .to_string(),
    ];
    assert!(run_scan(&args).is_err());
}
