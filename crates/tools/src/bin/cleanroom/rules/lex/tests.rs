use super::{Kind, literal_path, tokens};

fn kinds(src: &str) -> Vec<(Kind, String)> {
    tokens(src, 0)
        .into_iter()
        .map(|t| (t.kind, t.text))
        .collect()
}

#[test]
fn comments_strings_and_chars_hide_their_contents() {
    let toks = kinds("a /* b /* c */ d */ \"e // f\" 'g' '\\n' r#\"h\"# // i\nj");
    let words: Vec<&str> = toks
        .iter()
        .filter(|(k, _)| *k == Kind::Word)
        .map(|(_, t)| t.as_str())
        .collect();
    assert_eq!(words, ["a", "j"]);
}

#[test]
fn numbers_fields_and_operators_split_as_rust_does() {
    assert_eq!(
        kinds("t.2 1.5e-3 0..=15 x>>=2"),
        [
            (Kind::Word, "t".to_owned()),
            (Kind::Punct, ".".to_owned()),
            (Kind::Field, "2".to_owned()),
            (Kind::Num, "1.5e-3".to_owned()),
            (Kind::Num, "0".to_owned()),
            (Kind::Punct, "..=".to_owned()),
            (Kind::Num, "15".to_owned()),
            (Kind::Word, "x".to_owned()),
            (Kind::Punct, ">>=".to_owned()),
            (Kind::Num, "2".to_owned()),
        ]
    );
}

#[test]
fn lifetimes_are_not_chars_and_lines_count() {
    let toks = tokens("fn f<'a>(\n'b' ) {}", 0);
    assert!(toks.iter().any(|t| t.kind == Kind::Life && t.text == "'a"));
    assert!(toks.iter().any(|t| t.kind == Kind::Lit && t.line == 2));
}

#[test]
fn a_literal_path_is_a_plain_or_raw_string() {
    let toks = tokens("\"a/b.toml\" r#\"c.md\"# 'x' \"q\\\"\"", 0);
    let paths: Vec<Option<&str>> = toks.iter().map(literal_path).collect();
    assert_eq!(paths, [Some("a/b.toml"), Some("c.md"), None, None]);
}
