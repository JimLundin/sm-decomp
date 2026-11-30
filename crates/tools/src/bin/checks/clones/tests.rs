use std::fmt::Write as _;

use super::*;

/// A function of about 60 tokens, its names, numbers and body fixed by `name` and `step`.
fn stage(name: &str, step: u16) -> String {
    format!(
        "pub fn {name}(stage: &mut Stage, frames: &mut u16) -> Option<Next> {{\n\
         \x20   if *frames > 0 {{\n\
         \x20       *frames = frames.saturating_sub({step});\n\
         \x20       return None;\n\
         \x20   }}\n\
         \x20   match stage {{\n\
         \x20       Stage::Dim => {{ *stage = Stage::Dark; Some(Next::Wait) }}\n\
         \x20       Stage::Dark => Some(Next::Done),\n\
         \x20   }}\n\
         }}\n"
    )
}

fn tree(shapes: &mut Shapes, files: &[(&str, String)]) -> Tree {
    let mut tree = Tree::default();
    for (path, text) in files {
        tree.add(shapes, path, text);
    }
    tree
}

const SHORT: usize = 40;

#[test]
fn a_copy_with_other_names_is_one_clone_and_different_numbers_are_none() {
    let mut shapes = Shapes::default();
    let renamed = tree(
        &mut shapes,
        &[
            ("crates/clean/a/src/lib.rs", stage("fade_in", 1)),
            ("crates/clean/b/src/lib.rs", stage("fade_out", 1)),
        ],
    );
    let found = clones(&renamed, SHORT);
    assert_eq!(found.len(), 1);
    let paths: Vec<&str> = found
        .iter()
        .flat_map(|clone| clone.places.iter().map(|place| place.path.as_str()))
        .collect();
    assert_eq!(
        paths,
        ["crates/clean/a/src/lib.rs", "crates/clean/b/src/lib.rs"]
    );
    let numbers = tree(
        &mut shapes,
        &[
            ("crates/clean/a/src/lib.rs", stage("fade_in", 1)),
            ("crates/clean/b/src/lib.rs", stage("fade_out", 2)),
        ],
    );
    assert_eq!(clones(&numbers, SHORT * 2), []);
}

#[test]
fn comments_attributes_use_items_and_test_files_are_left_out() {
    let mut shapes = Shapes::default();
    let noted = format!(
        "use std::fmt;\n#[derive(Clone, Copy)]\n// a note\n{}",
        stage("fade_in", 1)
    );
    let found = clones(
        &tree(
            &mut shapes,
            &[
                ("crates/clean/a/src/lib.rs", noted),
                ("crates/clean/b/src/lib.rs", stage("fade_out", 1)),
                ("crates/clean/b/src/tests.rs", stage("fade_check", 1)),
            ],
        ),
        SHORT,
    );
    let places: Vec<String> = found
        .iter()
        .flat_map(|clone| {
            named(&clone.places)
                .split(", ")
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        places,
        [
            "crates/clean/a/src/lib.rs:4-13",
            "crates/clean/b/src/lib.rs:1-10"
        ]
    );
}

#[test]
fn main_holds_its_clones_and_a_new_copy_or_a_third_place_fails() {
    let mut shapes = Shapes::default();
    let two = [
        ("crates/clean/a/src/lib.rs", stage("fade_in", 1)),
        ("crates/clean/b/src/lib.rs", stage("fade_out", 1)),
    ];
    let base = clones(&tree(&mut shapes, &two), SHORT);
    let same = clones(&tree(&mut shapes, &two), SHORT);
    assert_eq!(findings(&same, &base), Vec::<String>::new());
    let mut three = two.to_vec();
    three.push(("crates/game/src/c.rs", stage("fade_again", 1)));
    let grown = findings(&clones(&tree(&mut shapes, &three), SHORT), &base);
    assert_eq!(grown.len(), 1);
    assert!(
        grown.iter().all(|line| line.starts_with("clone: ")
            && line.contains("written 3 times")
            && line.contains("crates/game/src/c.rs:1-10")),
        "{grown:?}"
    );
    let fresh = findings(
        &clones(
            &tree(
                &mut shapes,
                &[
                    ("crates/clean/a/src/lib.rs", stage("fade_in", 1)),
                    ("crates/clean/b/src/lib.rs", stage("fade_out", 1)),
                ],
            ),
            SHORT,
        ),
        &[],
    );
    assert_eq!(fresh.len(), 1);
}

#[test]
fn rows_of_one_shape_in_one_place_are_not_a_clone() {
    let rows = (0..40).fold(String::new(), |mut rows, row| {
        let _ = writeln!(
            rows,
            "    Row {{ name: Name::Room{row}, at: 8, next: Next::Wait }},"
        );
        rows
    });
    let mut shapes = Shapes::default();
    let found = clones(
        &tree(
            &mut shapes,
            &[(
                "crates/data/src/rows.rs",
                format!("const ROWS: [Row; 40] = [\n{rows}];\n"),
            )],
        ),
        SHORT,
    );
    assert!(families(&found).is_empty(), "{:?}", families(&found));
}

#[test]
fn the_engine_is_each_workspace_crate_the_app_links_once() {
    let listing = "app v0.1.0 (/repo/crates/app)\n\
                   game v0.1.0 (/repo/crates/game)\n\
                   types v0.1.0 (/repo/crates/clean/types)\n\
                   game v0.1.0 (/repo/crates/game) (*)\n\
                   serde v1.0.229\n";
    assert_eq!(
        sources(listing, Path::new("/repo")),
        [
            "crates/app/src",
            "crates/clean/types/src",
            "crates/game/src"
        ]
    );
}
