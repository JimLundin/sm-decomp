use super::{check, public_fns};
use crate::lexicon::Lexicon;
use crate::scan::Class;

fn names(src: &str) -> Vec<String> {
    public_fns(src)
        .into_iter()
        .map(|(name, _, _)| name)
        .collect()
}

#[test]
fn pub_fns_are_tagged() {
    assert_eq!(names("pub fn step() { Rolling }"), ["step"]);
    assert_eq!(names("pub const fn step() -> u8 { 1 }"), ["step"]);
}

#[test]
fn crate_visible_fns_are_tagged() {
    assert_eq!(names("pub(crate) fn step() { Rolling }"), ["step"]);
    assert_eq!(names("pub(crate) const fn step() -> u8 { 1 }"), ["step"]);
}

#[test]
fn parent_visible_fns_are_tagged() {
    assert_eq!(names("pub(super) fn step() { Rolling }"), ["step"]);
    assert_eq!(
        names("    pub(super) unsafe fn step() { Rolling }"),
        ["step"]
    );
}

#[test]
fn private_fns_are_not_tagged() {
    assert_eq!(names("fn step() { Rolling }"), Vec::<String>::new());
    assert_eq!(names("const fn step() -> u8 { 1 }"), Vec::<String>::new());
    assert_eq!(names("pub struct S; fn step() {}"), Vec::<String>::new());
    assert_eq!(names("pub fn_like(); let my_fn = 1;"), Vec::<String>::new());
}

#[test]
fn body_and_line_are_kept() {
    let found = public_fns("struct S;\nimpl S {\n    pub(crate) fn step(&self) { Rolling }\n}\n");
    assert_eq!(found.len(), 1);
    let (name, line, body) = found.first().cloned().unwrap_or_default();
    assert_eq!((name.as_str(), line), ("step", 3));
    assert!(body.contains("Rolling"));
}

/// A spec whose one entry cites one address, so its source is one routine.
const SPEC: &str = "### Rolling\n\nShe rolls ($91:8000).\n";

fn gate(model: &str) -> (usize, bool) {
    let mut failed = false;
    let source = [("model.rs".to_owned(), model.to_owned())];
    let (findings, _) = check(
        &Lexicon::default(),
        "spec.md",
        SPEC,
        "",
        &source,
        &mut failed,
    );
    let mapped = findings
        .iter()
        .filter(|f| f.class == Class::EntryPoint)
        .count();
    (mapped, failed)
}

#[test]
fn every_visible_step_is_gated() {
    for visibility in ["pub", "pub(crate)", "pub(super)"] {
        let model = format!("impl S {{\n    {visibility} fn step(&self) {{ Rolling }}\n}}\n");
        assert_eq!(gate(&model), (1, true), "{visibility}");
    }
    assert_eq!(gate("fn step() { Rolling }"), (0, true));
}

#[test]
fn literal_and_comment_braces_leave_entry_comments_in_the_body() {
    for literal in [
        r#""}""#,
        r#""escaped \" }""#,
        "\"multiline\n}\"",
        r###"r##"} "# pub fn fake() {"##"###,
        r#"b"}""#,
        r#"c"}""#,
        r##"br#"}"#"##,
        r##"cr#"}"#"##,
        "'}'",
        r"'\u{7d}'",
        r"'\x7d'",
        r"'\\'",
    ] {
        let model = format!(
            "pub fn step() {{ let value = {literal}; /* }} /* nested */ }} */ // }}\n/* Rolling */ }}"
        );
        assert_eq!(names(&model), ["step"], "{literal}");
        assert_eq!(gate(&model), (1, true), "{literal}");
    }
}

#[test]
fn fake_functions_and_declarations_do_not_acquire_bodies() {
    let model = r###"
// pub fn line_fake() { Rolling }
/* /* nested */ pub fn block_fake() { Rolling } */
const TEXT: &str = r##"pub fn string_fake() { Rolling }"##;
pub fn declaration();
fn private() { Rolling }
pub (in crate::scope)
    async unsafe fn real<'a>(value: &'a [u8; { 2 }]) { /* Rolling */ }
"###;
    assert_eq!(names(model), ["real"]);
    assert_eq!(gate(model), (1, true));
}

#[test]
fn signature_const_comparisons_do_not_hide_function_bodies() {
    for signature in [
        "pub fn step(value: [u8; if 1 < 2 { 1 } else { 2 }])",
        "pub fn step(value: [u8; if 2 > 1 { 1 } else { 2 }])",
        "pub fn step() -> Wrap<{ if 1 < 2 { 1 } else { 2 } }>",
        "pub fn step<F: Fn() -> Wrap<{ if 2 > 1 { 1 } else { 2 } }>>()",
    ] {
        let model = format!("{signature} {{ /* Rolling */ }}");
        assert_eq!(names(&model), ["step"], "{signature}");
        assert_eq!(gate(&model), (1, true), "{signature}");
        assert_eq!(
            public_fns(&model).first().map(|(_, _, body)| body.as_str()),
            Some("{ /* Rolling */ }")
        );
    }
}
