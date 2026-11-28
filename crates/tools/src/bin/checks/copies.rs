//! Lines a change adds to the engine that match a line of verify or import, the crates that see
//! the original. Production behaviour comes from a clean round, never from the original's side.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::changes;

const ENGINE: [&str; 4] = ["crates/game", "crates/runtime", "crates/data", "crates/app"];
const ORIGINAL: [&str; 2] = ["crates/verify", "crates/import"];

/// Normalised lines shorter than this say too little to be a copy: `Ok(())`, `None => {}`.
const SHORTEST: usize = 24;

/// A line with its whitespace runs collapsed, or `None` for a line too plain to name a copy:
/// short ones, comments, `use` lines, attributes and lines of brackets alone.
fn normal(line: &str) -> Option<String> {
    let text = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let plain = text.len() < SHORTEST
        || text.starts_with("//")
        || text.starts_with("#[")
        || text.starts_with("#![")
        || text
            .trim_start_matches("pub ")
            .trim_start_matches("pub(crate) ")
            .trim_start_matches("pub(super) ")
            .starts_with("use ")
        || text.chars().all(|c| "{}()[];, ".contains(c));
    (!plain).then_some(text)
}

/// Where a line of the original's side first appears.
#[derive(Clone)]
struct Origin {
    path: String,
    line: usize,
    at: Option<String>,
}

fn learn(origins: &mut HashMap<String, Origin>, path: &str, text: &str, at: Option<&str>) {
    for (line, text) in (1_usize..).zip(text.lines()) {
        if let Some(key) = normal(text) {
            origins.entry(key).or_insert_with(|| Origin {
                path: path.to_owned(),
                line,
                at: at.map(str::to_owned),
            });
        }
    }
}

/// Drops the lines the engine already held at the base: an idiom both sides share, such as
/// `let mut video = Video::default();`, names no copy.
fn forget(origins: &mut HashMap<String, Origin>, text: &str) {
    for line in text.lines() {
        if let Some(key) = normal(line) {
            origins.remove(&key);
        }
    }
}

fn finding(added: &changes::Added, origin: &Origin) -> String {
    let owner = if origin.path.starts_with("crates/import") {
        "import"
    } else {
        "verify"
    };
    let at = origin
        .at
        .as_ref()
        .map(|commit| format!(" at {}", commit.get(..9).unwrap_or(commit)))
        .unwrap_or_default();
    format!(
        "copy: {}:{}: this is {owner}'s code ({}:{}{at}); production behaviour comes from a clean \
         round through the observer: ask the observer for a spec",
        added.path, added.line, origin.path, origin.line
    )
}

/// Matched lines this close in the added file make a copied block.
const BLOCK_GAP: usize = 3;

/// Each added line that matches the original's side next to another one that does. A lone
/// match is an idiom both sides happen to write, such as `if let Some(step) = step {`; a copy
/// brings its neighbours.
fn findings(added: &[changes::Added], origins: &HashMap<String, Origin>) -> Vec<String> {
    let matched: Vec<_> = added
        .iter()
        .filter_map(|line| Some((line, origins.get(&normal(&line.text)?)?)))
        .collect();
    matched
        .iter()
        .filter(|(line, _)| {
            matched.iter().any(|(other, _)| {
                other.path == line.path
                    && other.line != line.line
                    && other.line.abs_diff(line.line) <= BLOCK_GAP
            })
        })
        .map(|(line, origin)| finding(line, origin))
        .collect()
}

pub fn run(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let base = changes::merge_base(root, base)?;
    let added = changes::added(root, &base, &ENGINE)?;
    if added.is_empty() {
        return Ok(Vec::new());
    }
    let mut origins = HashMap::new();
    for directory in ORIGINAL {
        let mut files = Vec::new();
        crate::crate_rules::rust_files(&root.join(directory), &mut files)?;
        for file in files {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let shown = file
                .strip_prefix(root)
                .unwrap_or(&file)
                .display()
                .to_string();
            learn(&mut origins, &shown, &text, None);
        }
    }
    for (path, text) in changes::files_at(root, &base, &ORIGINAL)? {
        learn(&mut origins, &path, &text, Some(&base));
    }
    for (_, text) in changes::files_at(root, &base, &ENGINE)? {
        forget(&mut origins, &text);
    }
    Ok(findings(&added, &origins))
}

#[cfg(test)]
mod tests {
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
}
