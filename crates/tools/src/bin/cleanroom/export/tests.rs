use std::fs;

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

/// What the review export makes of a crate whose test files are FILES: its error, or the
/// files it keeps.
fn review_copy(files: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let dir = std::env::temp_dir().join(format!("cleanroom-review-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let tests = dir.join("crates/clean/demo/tests");
    fs::create_dir_all(&tests).unwrap();
    fs::write(dir.join("crates/clean/demo/Cargo.toml"), "[package]\n").unwrap();
    for (name, text) in files {
        let file = tests.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let left = super::leave_out_spec_readers(&dir).map(|()| {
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
}

#[test]
fn a_scaffolded_crate_runs_no_doctest() {
    let dir = std::env::temp_dir().join(format!("cleanroom-doctest-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"crates/clean/types\"]\n\n[workspace.package]\nversion = \"0.0.0\"\nedition = \"2024\"\nlicense = \"MIT\"\npublish = false\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n",
    )
    .unwrap();
    super::scaffold(&dir, "types", "Types", "[dependencies]\n").unwrap();
    let lib = dir.join("crates/clean/types/src/lib.rs");
    let ran = dir.join("ran");
    let block = format!(
        "//!\n//! ```\n//! std::fs::write({:?}, \"\").unwrap();\n//! ```\n",
        ran.display().to_string()
    );
    fs::write(&lib, fs::read_to_string(&lib).unwrap() + &block).unwrap();
    let doc = std::process::Command::new("cargo")
        .current_dir(&dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .args(["test", "--offline", "--doc"])
        .output()
        .unwrap();
    let ran = ran.exists();
    fs::remove_dir_all(&dir).unwrap();
    assert!(
        doc.status.success(),
        "{}",
        String::from_utf8_lossy(&doc.stderr)
    );
    assert!(
        String::from_utf8_lossy(&doc.stdout).contains("running 0 tests"),
        "{}",
        String::from_utf8_lossy(&doc.stdout)
    );
    assert!(!ran, "cargo test --doc ran the doc comment's code block");
}

#[test]
fn the_implementer_s_export_carries_the_shared_mechanisms() {
    let implementer = super::entries("screens-title", super::Role::Implementer);
    assert!(implementer.iter().any(|entry| entry == super::MECHANISMS));
    let reviewer = super::entries("screens-title", super::Role::Reviewer);
    assert!(!reviewer.iter().any(|entry| entry == super::MECHANISMS));
    let template = super::cleanroom_md("screens-title");
    assert!(template.contains(super::MECHANISMS), "{template}");
}
