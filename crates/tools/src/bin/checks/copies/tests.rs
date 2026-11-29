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
fn a_block_of_lines_only_the_original_holds_is_named_with_its_places() {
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
        "fn shared() {\n    let blocks = door.blocks.iter().filter(|b| b.open);\n}\n",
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
            "crates/data/src/b.rs",
            2,
            "let blocks = door.blocks.iter().filter(|b| b.open);",
        ),
        added(
            "crates/data/src/b.rs",
            3,
            "let doors = room.doors.iter().filter(|d| d.shut);",
        ),
        added(
            "crates/data/src/c.rs",
            1,
            "let doors = room.doors.iter().filter(|d| d.shut);",
        ),
        added(
            "crates/data/src/c.rs",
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
                "copy: crates/data/src/c.rs:1: this is import's code (crates/import/src/doors.rs:2 at 012345678); {tail}"
            ),
            format!(
                "copy: crates/data/src/c.rs:2: this is import's code (crates/import/src/doors.rs:3 at 012345678); {tail}"
            ),
        ]
    );
}
