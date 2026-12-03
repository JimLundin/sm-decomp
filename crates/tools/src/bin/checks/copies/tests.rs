use super::*;

fn added(path: &str, line: usize, text: &str) -> changes::Added {
    changes::Added {
        path: path.to_owned(),
        line,
        text: text.to_owned(),
    }
}

#[test]
fn plain_lines_are_skipped_and_whitespace_does_not_matter() {
    assert_eq!(
        normal("  let  pose =\tPoseId(0);   // facing the screen"),
        Some("let pose = PoseId(0); // facing the screen".to_owned())
    );
    for plain in [
        "        }));",
        "Ok(())",
        "/// The pose Samus faces the screen in, from the original.",
        "pub(crate) use crate::replay::played::start::{State, Samus, Hud};",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
    ] {
        assert_eq!(normal(plain), None, "{plain}");
    }
}

#[test]
fn a_block_only_the_original_holds_outside_test_files_is_named_outside_test_files() {
    let mut origins = HashMap::new();
    learn(
        &mut origins,
        "crates/verify/src/start.rs",
        "fn a() {\n    const FACING_THE_SCREEN: PoseId = PoseId(0);\n    \
             let samus = Samus::fresh(FACING_THE_SCREEN);\n}\n",
        None,
    );
    learn(
        &mut origins,
        "crates/import/src/doors.rs",
        "let blocks = door.blocks.iter().filter(|b| b.open);\n\
             let doors = room.doors.iter().filter(|d| d.shut);\n\
             if let Some(step) = step.and_then(Step::next) {\n",
        Some("0123456789abcdef"),
    );
    forget(
        &mut origins,
        "crates/game/src/shared.rs",
        "fn shared() {\n    let blocks = door.blocks.iter().filter(|b| b.open);\n}\n",
    );
    forget(
        &mut origins,
        "crates/game/src/shared_tests.rs",
        "const FACING_THE_SCREEN: PoseId = PoseId(0);\n",
    );
    let added = [
        added(
            "crates/game/src/a.rs",
            7,
            "const FACING_THE_SCREEN: PoseId = PoseId(0);",
        ),
        added("crates/game/src/a.rs", 8, "}"),
        added(
            "crates/game/src/a.rs",
            10,
            "  let samus  = Samus::fresh(FACING_THE_SCREEN);",
        ),
        added(
            "crates/game/src/b.rs",
            2,
            "let blocks = door.blocks.iter().filter(|b| b.open);",
        ),
        added(
            "crates/game/src/b.rs",
            3,
            "let doors = room.doors.iter().filter(|d| d.shut);",
        ),
        added(
            "crates/game/src/c.rs",
            1,
            "let doors = room.doors.iter().filter(|d| d.shut);",
        ),
        added(
            "crates/game/src/c.rs",
            2,
            "if let Some(step) = step.and_then(Step::next) {",
        ),
        added(
            "crates/game/src/c/tests.rs",
            1,
            "let doors = room.doors.iter().filter(|d| d.shut);",
        ),
        added(
            "crates/game/src/c/tests.rs",
            2,
            "if let Some(step) = step.and_then(Step::next) {",
        ),
        added(
            "crates/game/src/c_tests.rs",
            1,
            "let doors = room.doors.iter().filter(|d| d.shut);",
        ),
        added(
            "crates/game/src/c_tests.rs",
            2,
            "if let Some(step) = step.and_then(Step::next) {",
        ),
    ];
    let tail = "production behaviour comes from a clean round through the observer: ask the \
                    observer for a spec";
    assert_eq!(
        findings(&added, &origins),
        [
            format!(
                "copy: crates/game/src/a.rs:7: this is verify's code (crates/verify/src/start.rs:2); {tail}"
            ),
            format!(
                "copy: crates/game/src/a.rs:10: this is verify's code (crates/verify/src/start.rs:3); {tail}"
            ),
            format!(
                "copy: crates/game/src/c.rs:1: this is import's code (crates/import/src/doors.rs:2 at 012345678); {tail}"
            ),
            format!(
                "copy: crates/game/src/c.rs:2: this is import's code (crates/import/src/doors.rs:3 at 012345678); {tail}"
            ),
        ]
    );
}
