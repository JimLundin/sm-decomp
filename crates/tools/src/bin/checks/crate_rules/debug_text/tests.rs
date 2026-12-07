use std::path::{Path, PathBuf};

use super::{debug_placeholder, findings, test_modules};

#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "the texts are the format strings the check reads"
)]
fn debug_placeholders_are_told_from_other_formats() {
    for text in ["{x:?}", "{:?}", "{0:#?}", "a {b} {c:>4?}", "{{}} {:?}"] {
        assert!(debug_placeholder(text), "{text}");
    }
    for text in ["{x}", "{:04x}", "{{x:?}}", "a ? b", "{x} :?"] {
        assert!(!debug_placeholder(text), "{text}");
    }
}

#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "the texts are the format strings the check reads"
)]
fn only_debug_text_outside_tests_and_failure_text_is_found() {
    let text = r#"
fn observe(pose: Pose) -> Observation {
    part("movement.pose", format!("{pose:?}"))
}
fn label(event: Event) -> String {
    format!("progress.events.{event}")
}
fn failure_text(fault: &impl Debug) -> String {
    format!("{fault:?}")
}
// format!("{commented:?}")
#[cfg(test)]
mod tests {
    fn shown(x: X) { assert!(x.ok(), "{x:?}"); }
}
#[test]
fn checked() { assert_eq!(a, b, "{a:?}"); }
fn after(why: Why) -> Outcome {
    data_failure(None, &format!(
        "intake {why:?}",
    ))
}
"#;
    let found: Vec<_> = findings(text)
        .into_iter()
        .map(|found| (found.line, found.item))
        .collect();
    assert_eq!(
        found,
        [(3, "fn observe".to_owned()), (20, "fn after".to_owned())]
    );
}

#[test]
fn modules_declared_for_tests_are_named_beside_their_parent() {
    let text = "mod live;\n#[cfg(test)]\nmod authored;\n#[cfg(test)]\nmod tests;\n";
    assert_eq!(
        test_modules(Path::new("src/replay.rs"), text),
        [
            PathBuf::from("src/replay/authored"),
            PathBuf::from("src/replay/tests")
        ]
    );
}
