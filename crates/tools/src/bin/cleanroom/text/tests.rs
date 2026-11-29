use super::{Tok, rust_spans, rust_tokens};

#[test]
fn nested_comments_and_raw_literals_do_not_emit_code_tokens() {
    let src = "/* outer /* nested */ fake } */\nr###\"text \"## }\nfn fake() {}\"###\nvisible";
    assert_eq!(
        rust_tokens(src),
        [(Tok::Str, 2), (Tok::Ident("visible".to_owned()), 4)]
    );
}

#[test]
fn spans_slice_original_unicode_source_and_track_lines() {
    let src = "/* é */\npub fn café() { let x = \"escaped\\\" }\"; }";
    let tokens = rust_spans(src);
    for token in &tokens {
        let original = src.get(token.start..token.end).unwrap();
        match &token.token {
            Tok::Ident(name) | Tok::Num(name) => assert_eq!(original, name),
            Tok::Punct(c) => assert_eq!(original, c.to_string()),
            Tok::Str => assert!(original.starts_with('"')),
        }
        assert_eq!(token.line, 2);
    }
    assert_eq!(
        tokens
            .iter()
            .filter(|t| matches!(t.token, Tok::Punct('{' | '}')))
            .count(),
        2
    );
}
