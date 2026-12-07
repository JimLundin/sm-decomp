use std::fs;
use std::path::Path;

use crate::process::{git, output};

#[test]
fn the_export_s_git_never_packs_on_its_own() {
    let dir = std::env::temp_dir().join(format!("cleanroom-export-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    super::init(&dir).unwrap();
    let get = |key: &str| output(git(&dir).args(["config", "--get", key]));
    let (gc, maintenance) = (get("gc.auto"), get("maintenance.auto"));
    let folders = ["info", "hooks"].map(|f| dir.join(".git").join(f).is_dir());
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(gc.unwrap(), "0\n");
    assert_eq!(maintenance.unwrap(), "false\n");
    assert_eq!(folders, [true, true]);
}

fn review_copy(files: &[(&str, &str)]) -> Result<Vec<String>, String> {
    review_copy_of(files, "Review crates/clean/demo/tests/vectors.rs.")
}

fn review_copy_of(files: &[(&str, &str)], brief: &str) -> Result<Vec<String>, String> {
    let dir = std::env::temp_dir().join(format!(
        "cleanroom-review-{}-{}",
        std::process::id(),
        brief.len()
    ));
    let _ = fs::remove_dir_all(&dir);
    let tests = dir.join("crates/clean/demo/tests");
    fs::create_dir_all(&tests).unwrap();
    fs::write(dir.join("crates/clean/demo/Cargo.toml"), "[package]\n").unwrap();
    for (name, text) in files {
        let file = tests.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let reviewed = super::reviewed_crates(brief);
    let left = super::leave_out_spec_readers(&dir, &reviewed).map(|()| {
        let mut kept: Vec<String> = fs::read_dir(&tests)
            .unwrap()
            .map(|f| f.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        kept.sort();
        kept
    });
    fs::remove_dir_all(&dir).unwrap();
    left
}

#[test]
fn the_review_copy_keeps_a_test_that_runs_the_vectors() {
    let spec = "const SPEC: &str = include_str!(\"../../../../docs/behaviours/demo.md\");\n";
    let run = "fn vectors() -> String { vector_file::read(\"demo\").unwrap() }\n";
    let both = format!("{spec}{run}");
    let combined = review_copy(&[("vectors.rs", &both)]).unwrap_err();
    assert!(
        combined.contains("every test target that runs vectors reads docs/"),
        "{combined}"
    );
    let split = review_copy(&[("spec.rs", spec), ("vectors.rs", run)]);
    assert_eq!(split.unwrap(), ["vectors.rs"]);
    let cross_checked = review_copy(&[("spec.rs", &both), ("vectors.rs", run)]);
    assert_eq!(cross_checked.unwrap(), ["vectors.rs"]);
    let harness = format!("{spec}mod support;\n");
    let in_a_module = review_copy(&[("vectors.rs", &harness), ("support/mod.rs", run)]);
    assert!(in_a_module.is_err(), "{in_a_module:?}");
    let elsewhere = review_copy_of(
        &[("vectors.rs", &both)],
        "Review crates/clean/player/src/lib.rs.",
    );
    assert_eq!(elsewhere.unwrap(), Vec::<String>::new());
}

#[test]
fn the_crates_under_review_are_the_clean_crates_the_brief_names() {
    let brief = "Read crates/clean/player/src/movement.rs and crates/clean/types/src/lib.rs,\n\
                 then crates/clean/player/tests/x.rs; not crates/vector_file/src/lib.rs, \
                 crates/clean/README or crates/clean/../game/src.";
    let reviewed: Vec<String> = super::reviewed_crates(brief).into_iter().collect();
    assert_eq!(reviewed, ["player", "types"]);
    assert!(super::reviewed_crates("Review the change.").is_empty());
}

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

fn tree(args: &[&str]) -> String {
    output(crate::process::host_git(repo()).args(args)).unwrap()
}

#[test]
fn the_export_carries_specs_and_vector_files_but_no_note_beside_them() {
    let listing = [
        "crates/clean/player/src/lib.rs",
        "crates/clean/.clippy.toml",
        "crates/vector_file/src/lib.rs",
        "docs/behaviours/samus-movement.md",
        "docs/behaviours/samus-movement.decode.md",
        "docs/behaviours/screens-explosion.gaps.md",
        "docs/behaviours/ceres-escape.survey.md",
        "docs/behaviours/play-time-ceres.sources.toml",
        "docs/behaviours/notes/old.md",
        "docs/behaviours/.md",
        "scenarios/vectors/samus-movement.toml",
        "scenarios/vectors/samus-movement.md",
        "scenarios/vectors/held/samus-movement.toml",
        "docs/cleanroom/DESIGN.md",
    ]
    .join("\0");
    assert_eq!(
        super::carried_files(&listing),
        [
            "crates/clean/player/src/lib.rs",
            "crates/clean/.clippy.toml",
            "crates/vector_file/src/lib.rs",
            "docs/behaviours/samus-movement.md",
            "scenarios/vectors/samus-movement.toml",
            "docs/cleanroom/DESIGN.md",
        ]
    );
}

#[test]
fn the_export_lists_the_clean_workspace_and_nothing_of_the_engine_or_its_verifier() {
    for role in [super::Role::Implementer, super::Role::Reviewer] {
        for entry in super::entries(role) {
            if entry.starts_with("crates/") {
                assert!(
                    entry == super::CLEAN || entry == crate::rules::VECTOR_FILE,
                    "{entry}"
                );
            }
            assert!(!entry.starts_with("docs/architecture"), "{entry}");
            assert!(!entry.starts_with("tools"), "{entry}");
        }
    }
    let reviewer = super::entries(super::Role::Reviewer);
    assert!(!reviewer.iter().any(|entry| entry.starts_with("docs/")));
}

#[test]
fn the_export_of_the_trunk_holds_every_clean_crate_spec_and_vector_file() {
    let roots = super::entries(super::Role::Implementer);
    let listed = tree(
        &[
            &["ls-tree", "-r", "-z", "--name-only", "HEAD", "--"][..],
            &roots,
        ]
        .concat(),
    );
    let files = super::carried_files(&listed);
    let all = tree(&["ls-tree", "-r", "-z", "--name-only", "HEAD"]);
    let mut specs = 0;
    for path in all.split('\0').filter(|p| !p.is_empty()) {
        let spec = path
            .strip_prefix("docs/behaviours/")
            .and_then(|name| name.strip_suffix(".md"))
            .is_some_and(|stem| !stem.contains(['.', '/']));
        specs += usize::from(spec);
        let wanted = path.starts_with("crates/clean/")
            || path.starts_with("crates/vector_file/")
            || spec
            || (path.starts_with("scenarios/vectors/")
                && Path::new(path).extension().is_some_and(|e| e == "toml"))
            || roots.contains(&path);
        assert_eq!(files.iter().any(|f| f == path), wanted, "{path}");
    }
    assert!(specs > 20, "{specs} specs");
    for file in &files {
        for note in [".decode.md", ".gaps.md", ".survey.md", ".sources.toml"] {
            assert!(!file.ends_with(note), "{file}");
        }
        for engine in ["game", "verify", "data", "import", "tools", "oracle", "app"] {
            assert!(!file.starts_with(&format!("crates/{engine}/")), "{file}");
        }
    }
}

#[test]
fn a_domain_exports_from_the_area_crate_its_model_entry_names() {
    let head = tree(&["rev-parse", "HEAD"]);
    let area = |domain: &str| super::area_of(repo(), head.trim(), domain);
    assert_eq!(area("samus-movement").unwrap(), "player");
    assert_eq!(area("shared-random").unwrap(), "shared_random");
    let unknown = area("world-fog").unwrap_err();
    assert!(unknown.contains("no [[model]] entry"), "{unknown}");
}

#[test]
fn the_implementer_s_export_carries_the_shared_mechanisms() {
    let implementer = super::entries(super::Role::Implementer);
    assert!(implementer.contains(&super::MECHANISMS));
    let reviewer = super::entries(super::Role::Reviewer);
    assert!(!reviewer.contains(&super::MECHANISMS));
    let template = super::cleanroom_md("screens-title", "scenes");
    assert!(template.contains(super::MECHANISMS), "{template}");
    assert!(template.contains("`crates/clean/scenes`"), "{template}");
}
