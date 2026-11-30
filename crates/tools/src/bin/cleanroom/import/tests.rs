use std::fs;
use std::path::{Path, PathBuf};

use super::{
    Import, Mirror, git_breaches, parameter_entries, refused, register_deny, register_model, run_at,
};
use crate::process::{Lane, git, output};

const MODEL: &str = "crates/clean/world_haze";

#[test]
fn a_patch_may_touch_only_the_sources_and_manifests_of_the_shared_types_and_its_model() {
    for path in [
        "crates/clean/types/src/lib.rs",
        "crates/clean/types/Cargo.toml",
        "crates/clean/world_haze/Cargo.toml",
        "crates/clean/world_haze/src/lib.rs",
        "crates/clean/world_haze/src/motion/step.rs",
        "crates/clean/world_haze/tests/vectors.rs",
    ] {
        assert_eq!(refused(path, MODEL), None, "{path}");
    }
    for path in [
        "crates/clean/world_hazel/src/lib.rs",
        "crates/clean/samus_movement/src/lib.rs",
        "crates/vector_file/src/lib.rs",
        "docs/behaviours/world-haze.md",
        "Cargo.toml",
        ".cargo/config.toml",
        "crates/clean/world_haze/.cargo/config.toml",
        "crates/clean/world_haze/.gitattributes",
        "crates/clean/world_haze/src/.gitattributes",
        "crates/clean/world_haze/build.rs",
        "crates/clean/world_haze/src/build.rs",
        "crates/clean/world_haze/src/.hidden.rs",
        "crates/clean/world_haze/src/lib.txt",
        "crates/clean/world_haze/benches/b.rs",
        "crates/clean/world_haze/Cargo.lock",
    ] {
        assert!(refused(path, MODEL).is_some(), "{path}");
    }
}

/// An export of `world-haze` with its lane folder and a lane branch to import onto, all in
/// one temporary folder that is removed on drop.
struct Round {
    base: PathBuf,
    lane: Lane,
    repo: PathBuf,
}

impl Drop for Round {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn run(dir: &Path, args: &[&str]) -> String {
    output(git(dir).args(args)).unwrap()
}

fn write(dir: &Path, path: &str, text: &str) {
    let target = dir.join(path);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(target, text).unwrap();
}

impl Round {
    fn new(tag: &str) -> Self {
        let base =
            std::env::temp_dir().join(format!("cleanroom-import-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let lane = Lane {
            export: base.join("world-haze"),
            dir: base.join("world-haze.lane"),
        };
        let repo = base.join("repo");
        for dir in [&lane.export, &lane.dir, &repo] {
            fs::create_dir_all(dir).unwrap();
        }
        for dir in [&lane.dir, &repo] {
            run(dir, &["init", "-q", "--template=", "-b", "main"]);
        }
        // The import commits with the host repository's identity; give this one its own, so
        // the test needs no global git configuration.
        for (key, value) in [("user.name", "lane"), ("user.email", "lane@invalid")] {
            run(&repo, &["config", key, value]);
        }
        crate::export::init(&lane.export).unwrap();
        lane.record_git().unwrap();
        for krate in ["types", "world_haze"] {
            let manifest = format!("[package]\nname = \"{krate}\"\n");
            write(
                &lane.export,
                &format!("crates/clean/{krate}/Cargo.toml"),
                &manifest,
            );
            write(
                &lane.export,
                &format!("crates/clean/{krate}/src/lib.rs"),
                "//! A crate.\n",
            );
        }
        run(&lane.export, &["add", "-A"]);
        run(
            &lane.export,
            &["commit", "-q", "-m", "Clean-room export: world-haze"],
        );
        fs::write(
            lane.export_root(),
            run(&lane.export, &["rev-parse", "HEAD"]),
        )
        .unwrap();
        write(&repo, "README.md", "lane\n");
        run(&repo, &["add", "-A"]);
        run(&repo, &["commit", "-q", "-m", "lane"]);
        Self { base, lane, repo }
    }

    fn commit(&self, message: &str) {
        run(&self.lane.export, &["add", "-A"]);
        run(&self.lane.export, &["commit", "-q", "-m", message]);
    }

    /// The import's refusal, after checking it applied nothing.
    fn refusal(&self) -> String {
        let before = run(&self.repo, &["rev-parse", "HEAD"]);
        let result = run_at(&self.repo, &self.lane, "world-haze");
        assert_eq!(run(&self.repo, &["rev-parse", "HEAD"]), before);
        assert_eq!(run(&self.repo, &["status", "--porcelain"]), "");
        result.expect_err("the import was refused")
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

const TRAILER: &str = "model: a change\n\nRole: implementer";

#[test]
fn the_import_refuses_a_commit_outside_the_model() {
    let round = Round::new("outside");
    write(
        &round.lane.export,
        "docs/behaviours/world-haze.md",
        "changed\n",
    );
    round.commit(TRAILER);
    assert!(
        round
            .refusal()
            .contains("docs/behaviours/world-haze.md is outside")
    );
}

#[test]
fn the_import_refuses_a_symlink() {
    let round = Round::new("symlink");
    std::os::unix::fs::symlink(
        "/etc/passwd",
        round.lane.export.join(MODEL).join("src/link.rs"),
    )
    .unwrap();
    round.commit(TRAILER);
    assert!(
        round
            .refusal()
            .contains("src/link.rs is a symlink or submodule")
    );
}

#[test]
fn the_import_refuses_a_submodule() {
    let round = Round::new("submodule");
    let head = run(&round.lane.export, &["rev-parse", "HEAD"]);
    let entry = format!("160000,{},{MODEL}/src/sub", head.trim());
    run(
        &round.lane.export,
        &["update-index", "--add", "--cacheinfo", &entry],
    );
    run(&round.lane.export, &["commit", "-q", "-m", TRAILER]);
    assert!(
        round
            .refusal()
            .contains("src/sub is a symlink or submodule")
    );
}

#[test]
fn the_import_refuses_a_commit_without_the_role_trailer() {
    let round = Round::new("trailer");
    write(
        &round.lane.export,
        &format!("{MODEL}/src/lib.rs"),
        "//! Changed.\n",
    );
    round.commit("model: a change");
    assert!(round.refusal().contains("no 'Role: implementer' trailer"));
}

#[test]
fn the_import_refuses_an_attributes_file() {
    let round = Round::new("attributes");
    write(
        &round.lane.export,
        &format!("{MODEL}/.gitattributes"),
        "*.rs -diff\n",
    );
    round.commit(TRAILER);
    assert!(
        round
            .refusal()
            .contains("/.gitattributes is an attributes file")
    );
}

#[test]
fn the_import_refuses_a_build_script_an_attributes_file_hides() {
    let round = Round::new("build");
    write(
        &round.lane.export,
        &format!("{MODEL}/.gitattributes"),
        "build.rs export-ignore\n",
    );
    write(
        &round.lane.export,
        &format!("{MODEL}/build.rs"),
        "fn main() {}\n",
    );
    round.commit(TRAILER);
    assert!(round.refusal().contains("/build.rs is a build script"));
}

#[test]
fn the_import_refuses_a_hidden_file() {
    let round = Round::new("hidden");
    write(
        &round.lane.export,
        &format!("{MODEL}/src/.hidden.rs"),
        "fn f() {}\n",
    );
    round.commit(TRAILER);
    assert!(round.refusal().contains("src/.hidden.rs is hidden"));
}

#[test]
fn the_import_refuses_a_history_that_does_not_start_at_the_export() {
    let round = Round::new("root");
    run(
        &round.lane.export,
        &["checkout", "-q", "--orphan", "forged"],
    );
    round.commit(TRAILER);
    run(&round.lane.export, &["branch", "-q", "-M", "main"]);
    assert!(
        round
            .refusal()
            .contains("doesn't start at its export commit")
    );
}

#[test]
fn the_import_refuses_an_export_whose_git_holds_more_than_a_session_leaves() {
    let round = Round::new("breach");
    write(
        &round.lane.export,
        &format!("{MODEL}/src/lib.rs"),
        "//! Changed.\n",
    );
    round.commit(TRAILER);
    let git = round.lane.export.join(".git");
    assert_eq!(git_breaches(&round.lane).unwrap(), Vec::<String>::new());
    for (made, found) in [
        ("hooks/post-checkout", "is not the empty exported folder"),
        ("info/attributes", "is not the empty exported folder"),
        (
            "hooks/sub/post-checkout",
            "is not the empty exported folder",
        ),
        ("config.worktree", "is not git's"),
        ("commondir", "is not git's"),
        ("packed-refs", "is not git's"),
        ("objects/info/alternates", "points git elsewhere"),
    ] {
        write(&git, made, "x\n");
        let refusal = round.refusal();
        assert!(refusal.contains(found), "{made}: {refusal}");
        let _ = fs::remove_file(git.join(made));
    }
    let _ = fs::remove_dir(git.join("hooks/sub"));
    let config = fs::read(git.join("config")).unwrap();
    write(&git, "config", "[core]\n\tfsmonitor = /bin/true\n");
    assert!(
        round
            .refusal()
            .contains("is not the exported configuration")
    );
    fs::write(git.join("config"), &config).unwrap();
    let moved = round.base.join("moved-git");
    fs::rename(&git, &moved).unwrap();
    copy(&moved, &git);
    assert!(
        round
            .refusal()
            .contains("is not the folder `cleanroom export` made")
    );
    fs::remove_dir_all(&git).unwrap();
    fs::rename(&moved, &git).unwrap();
    std::os::unix::fs::symlink("/etc", git.join("refs/link")).unwrap();
    assert!(round.refusal().contains("is not a file or folder"));
    fs::remove_file(git.join("refs/link")).unwrap();
    let nested = round.lane.export.join(MODEL).join("src");
    for (made, folder) in [("target/x/.git", true), ("src/.git", false)] {
        let path = round.lane.export.join(MODEL).join(made);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        if folder {
            fs::create_dir(&path).unwrap();
        } else {
            fs::write(&path, "gitdir: /etc\n").unwrap();
        }
        let refusal = round.refusal();
        assert!(
            refusal.contains(&format!("{} is a .git other than", path.display())),
            "{made}: {refusal}"
        );
        let _ = fs::remove_dir(&path).or_else(|_| fs::remove_file(&path));
    }
    std::os::unix::fs::symlink("/etc", nested.join(".git")).unwrap();
    assert!(round.refusal().contains("is a .git other than"));
}

#[test]
fn the_mirror_refuses_objects_over_its_cap() {
    let round = Round::new("cap");
    let mut state = 0x2545_f491_u32;
    let noise: String = (0..3 << 20)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            char::from(b'a'.saturating_add(u8::try_from(state % 26).unwrap_or(0)))
        })
        .collect();
    write(&round.lane.export, &format!("{MODEL}/src/big.rs"), &noise);
    round.commit(TRAILER);
    let over = Mirror::of(&round.lane, &round.base.join("small.git"), 1);
    let under = Mirror::of(&round.lane, &round.base.join("large.git"), 1024);
    assert!(
        over.err()
            .is_some_and(|e| e.contains("over CLEANROOM_MIRROR_MAX_MB=1"))
    );
    assert!(under.is_ok());
}

#[test]
fn the_code_rules_read_what_an_attributes_file_would_leave_out_of_an_archive() {
    let round = Round::new("archive");
    write(
        &round.lane.export,
        &format!("{MODEL}/.gitattributes"),
        "build.rs export-ignore\n",
    );
    write(
        &round.lane.export,
        &format!("{MODEL}/build.rs"),
        "fn main() {}\n",
    );
    round.commit(TRAILER);
    let mirror = Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap();
    let import = Import {
        repo: repo.to_owned(),
        domain: "world-haze".to_owned(),
        model: MODEL.to_owned(),
        mirror,
        root: String::new(),
    };
    let mut out = String::new();
    let refusal = import
        .rules(&round.base.join("head"), &mut out)
        .unwrap_err();
    assert!(refusal.contains("build.rs"), "{refusal}");
}

#[test]
fn the_code_rules_run_again_on_the_applied_branch() {
    let round = Round::new("applied");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap();
    for path in ["Cargo.toml", "tools/cleanroom/allowed_deps.txt"] {
        write(
            &round.repo,
            path,
            &fs::read_to_string(repo.join(path)).unwrap(),
        );
    }
    run(&round.repo, &["add", "-A"]);
    run(&round.repo, &["commit", "-q", "-m", "trusted"]);
    let before = run(&round.repo, &["rev-parse", "HEAD"]);
    write(&round.repo, &format!("{MODEL}/build.rs"), "fn main() {}\n");
    run(&round.repo, &["add", "-A"]);
    run(&round.repo, &["commit", "-q", "-m", "applied"]);
    let applied = run(&round.repo, &["rev-parse", "HEAD"]);
    let import = Import {
        repo: round.repo.clone(),
        domain: "world-haze".to_owned(),
        model: MODEL.to_owned(),
        mirror: Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap(),
        root: String::new(),
    };
    let mut out = String::new();
    let refusal = import
        .applied(before.trim(), applied.trim(), &mut out)
        .unwrap_err();
    assert!(refusal.contains("build.rs"), "{refusal}");
    assert_eq!(run(&round.repo, &["rev-parse", "HEAD"]), before);
}

/// The workspace's own copy of PATH.
fn trunk(path: &str) -> String {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap();
    fs::read_to_string(repo.join(path)).unwrap()
}

/// The wrappers of the deny.toml row for KRATE.
fn wrappers_of(deny: &str, krate: &str) -> Vec<String> {
    let rules: toml::Table = toml::from_str(deny).unwrap();
    let rows = rules["bans"]["deny"].as_array().unwrap();
    let row = rows
        .iter()
        .find(|r| r["crate"].as_str() == Some(krate))
        .unwrap_or_else(|| panic!("no row for {krate}"));
    row["wrappers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_new_model_takes_its_deny_rows_as_the_file_orders_them() {
    let before = trunk("deny.toml");
    let after = register_deny(&before, "world_fog").unwrap();
    let mut types = wrappers_of(&before, "types");
    types.push("world_fog".to_owned());
    assert_eq!(wrappers_of(&after, "types"), types);
    let mut vectors = wrappers_of(&before, "vector_file");
    vectors.push("world_fog".to_owned());
    vectors.sort();
    assert_eq!(wrappers_of(&after, "vector_file"), vectors);
    assert_eq!(wrappers_of(&after, "world_fog"), ["game", "verify"]);
    let own = "  { crate = \"world_fog\", wrappers = [\"game\", \"verify\"], reason = \"MODEL §5: a model depends on types only\" },";
    let (old, new): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let at = new.iter().position(|l| *l == own).unwrap();
    assert!(new[at + 1].starts_with("  { crate = \"vector_file\""));
    let changed =
        |l: &&str| l.contains("crate = \"types\"") || l.contains("crate = \"vector_file\"");
    let kept = |lines: &[&str]| -> Vec<String> {
        lines
            .iter()
            .filter(|l| !changed(l) && **l != own)
            .map(|l| (*l).to_owned())
            .collect()
    };
    assert_eq!(kept(&new), kept(&old));
    assert_eq!(new.len(), old.len() + 1);
    assert_eq!(register_deny(&after, "world_fog").unwrap(), after);
}

#[test]
fn a_model_already_registered_keeps_its_deny_rows() {
    let before = trunk("deny.toml");
    assert_eq!(register_deny(&before, "world_shaft_entry").unwrap(), before);
    assert!(register_deny("[bans]\ndeny = []\n", "world_fog").is_err());
}

#[test]
fn a_new_model_takes_a_plan_entry_after_the_last_one() {
    let before = trunk("docs/architecture/domains.toml");
    let after = register_model(&before, "world-fog").unwrap();
    let last = before.rfind("[[model]]\n").unwrap();
    let end = last + before[last..].find("\n\n").unwrap() + 2;
    assert_eq!(
        after,
        format!(
            "{}[[model]]\nname = \"world-fog\"\n\n{}",
            &before[..end],
            &before[end..]
        )
    );
    let plan: toml::Table = toml::from_str(&after).unwrap();
    let models = plan["model"].as_array().unwrap();
    assert_eq!(models.last().unwrap()["name"].as_str(), Some("world-fog"));
    assert_eq!(register_model(&after, "world-fog").unwrap(), after);
    assert!(register_model("[[domain]]\nname = \"x\"\n", "world-fog").is_err());
}

#[test]
fn the_parameter_entries_are_the_headings_whose_switch_is_a_parameter() {
    let spec = "### Drifts (rule)\n- switch: none\n\n### Thickens\n- switch: **Parameter** depth\n\n### Fades\n- switch: parameter\n- switch: parameter\n### Lone\n";
    assert_eq!(parameter_entries(spec), ["Thickens", "Fades"]);
}

const DENY_RULES: &str = "[bans]\ndeny = [\n  { crate = \"types\", wrappers = [\"game\", \"world_quake\"] },\n  { crate = \"world_quake\", wrappers = [\"game\", \"verify\"] },\n  { crate = \"vector_file\", wrappers = [\"world_quake\"] },\n]\n";
const PLAN: &str = "[[model]]\nname = \"world-quake\"\n\n[[domain]]\nname = \"world\"\n";

#[test]
fn the_scaffold_registers_a_new_model_and_names_the_owners_file_it_lacks() {
    let round = Round::new("scaffold");
    write(
        &round.repo,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/clean/*\"]\nresolver = \"3\"\n",
    );
    write(&round.repo, "deny.toml", DENY_RULES);
    write(&round.repo, "docs/architecture/domains.toml", PLAN);
    write(
        &round.repo,
        "docs/behaviours/world-haze.md",
        "# World haze\n\n### Thickens\n- switch: parameter\n\n### Clears\n- switch: parameter\n",
    );
    run(&round.repo, &["add", "-A"]);
    run(&round.repo, &["commit", "-q", "-m", "trusted"]);
    let root = run(&round.lane.export, &["rev-parse", "HEAD"])
        .trim()
        .to_owned();
    let import = Import {
        repo: round.repo.clone(),
        domain: "world-haze".to_owned(),
        model: MODEL.to_owned(),
        mirror: Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap(),
        root,
    };
    let mut out = String::new();
    import.scaffold(&mut out).unwrap();
    import.owners(&mut out).unwrap();
    assert_eq!(run(&round.repo, &["status", "--porcelain"]), "");
    let files = run(&round.repo, &["show", "--name-only", "--format=", "HEAD"]);
    for path in [
        "deny.toml",
        "docs/architecture/domains.toml",
        "Cargo.lock",
        "crates/clean/world_haze/Cargo.toml",
    ] {
        assert!(files.lines().any(|l| l == path), "{path} in {files}");
    }
    let deny = fs::read_to_string(round.repo.join("deny.toml")).unwrap();
    assert_eq!(deny, register_deny(DENY_RULES, "world_haze").unwrap());
    let plan = fs::read_to_string(round.repo.join("docs/architecture/domains.toml")).unwrap();
    assert_eq!(plan, register_model(PLAN, "world-haze").unwrap());
    assert!(
        out.contains("import: add tools/cleanroom/adjusted_rule_owners/world-haze.toml, an owner for each rule of the Parameter entries Thickens, Clears\n"),
        "{out}"
    );
    write(
        &round.repo,
        "tools/cleanroom/adjusted_rule_owners/world-haze.toml",
        "[owners]\n",
    );
    let mut again = String::new();
    import.scaffold(&mut again).unwrap();
    import.owners(&mut again).unwrap();
    assert_eq!(again, "");
}

/// The lane branch of ROUND with the trusted files cargo reads, the tools project's files
/// the relay's `image` runs from, and the clean crates `types` and the model, with FILES
/// over them, committed as if `git am` had applied them; and an import of it, with the
/// commit before them.
fn applied(round: &Round, files: &[(&str, &str)]) -> (Import, String) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap();
    let relay = run(
        repo,
        &[
            "ls-files",
            "tools/pyproject.toml",
            "tools/uv.lock",
            "tools/src/sm_tools/__init__.py",
            "tools/src/sm_tools/core",
            "tools/src/sm_tools/cleanroom",
        ],
    );
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "tools/cleanroom/allowed_deps.txt",
        "crates/clean/.clippy.toml",
    ]
    .into_iter()
    .chain(relay.lines())
    {
        write(
            &round.repo,
            path,
            &fs::read_to_string(repo.join(path)).unwrap(),
        );
    }
    run(&round.repo, &["add", "-A"]);
    run(&round.repo, &["commit", "-q", "-m", "trusted"]);
    let before = run(&round.repo, &["rev-parse", "HEAD"]).trim().to_owned();
    for krate in ["types", "world_haze"] {
        write(
            &round.repo,
            &format!("crates/clean/{krate}/Cargo.toml"),
            &manifest(krate),
        );
        write(
            &round.repo,
            &format!("crates/clean/{krate}/src/lib.rs"),
            "//! A crate.\n",
        );
    }
    for (path, text) in files {
        write(&round.repo, path, text);
    }
    run(&round.repo, &["add", "-A"]);
    run(&round.repo, &["commit", "-q", "-m", "applied"]);
    let import = Import {
        repo: round.repo.clone(),
        domain: "world-haze".to_owned(),
        model: MODEL.to_owned(),
        mirror: Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap(),
        root: String::new(),
    };
    (import, before)
}

fn found(dir: &Path, name: &str) -> bool {
    fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let path = e.path();
        e.file_name() == name || (path.is_dir() && found(&path, name))
    })
}

#[test]
fn the_import_lints_a_model_in_the_box() {
    let round = Round::new("lint");
    let (import, before) = applied(&round, &[]);
    let scratch = round.base.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let (clean, failed) = import
        .clippy(&scratch, &before, 1, &mut String::new())
        .unwrap();
    assert!(!failed, "{clean}");
    assert!(clean.contains("IMPORT OK 1 commits"), "{clean}");
    write(
        &round.repo,
        &format!("{MODEL}/src/lib.rs"),
        "//! A crate.\npub fn f() {}\n",
    );
    run(&round.repo, &["commit", "-q", "-am", "not const"]);
    let (lint, failed) = import
        .clippy(&scratch, &before, 1, &mut String::new())
        .unwrap();
    assert!(failed, "{lint}");
    assert!(lint.contains("this could be a `const fn`"), "{lint}");
}

fn manifest(krate: &str) -> String {
    format!(
        "[package]\nname = \"{krate}\"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\npublish.workspace = true\ndescription = \"A crate\"\n\n[lib]\ndoctest = false\n\n[lints]\nworkspace = true\n"
    )
}

fn spec_test(domain: &str) -> String {
    format!(
        "//! The spec.\n\n#[test]\nfn the_spec_names_the_domain() {{\n    assert!(include_str!(\"../../../../docs/behaviours/{domain}.md\").contains(\"World\"));\n}}\n"
    )
}

#[test]
fn the_box_lints_crates_whose_tests_include_their_specs() {
    let round = Round::new("spec");
    let (import, before) = applied(
        &round,
        &[
            ("docs/behaviours/world-haze.md", "# World haze\n"),
            (&format!("{MODEL}/tests/spec.rs"), &spec_test("world-haze")),
            ("docs/behaviours/world-mist.md", "# World mist\n"),
            (
                "crates/clean/world_mist/Cargo.toml",
                &manifest("world_mist"),
            ),
            ("crates/clean/world_mist/src/lib.rs", "//! A crate.\n"),
            (
                "crates/clean/world_mist/tests/spec.rs",
                &spec_test("world-mist"),
            ),
        ],
    );
    let scratch = round.base.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let (lint, failed) = import
        .clippy(&scratch, &before, 1, &mut String::new())
        .unwrap();
    assert!(!failed, "{lint}");
    assert!(lint.contains("IMPORT OK 1 commits"), "{lint}");
}

/// The capability rule end to end: a model that reads a file or changes an owner, applied,
/// linted in the box under the real `crates/clean/.clippy.toml`, and taken back.
#[test]
fn the_boxed_clippy_refuses_a_model_that_reaches_outside_its_process() {
    for (tag, call, path) in [
        (
            "read",
            "std::fs::read(\"/etc/passwd\").map_or(0, |b| b.len())",
            "std::fs::read",
        ),
        (
            "chown",
            "usize::from(std::os::unix::fs::chown(\"/tmp/x\", Some(0), None).is_ok())",
            "std::os::unix::fs::chown",
        ),
    ] {
        let round = Round::new(&format!("capability-{tag}"));
        let lib = format!(
            "//! A crate.\n\n/// Reaches outside.\n#[must_use]\npub fn reach() -> usize {{\n    {call}\n}}\n"
        );
        let model = format!("{MODEL}/src/lib.rs");
        let (import, before) = applied(&round, &[(&model, &lib)]);
        let scratch = round.base.join("scratch");
        fs::create_dir_all(&scratch).unwrap();
        let refusal = import
            .clippy(&scratch, &before, 1, &mut String::new())
            .unwrap_err();
        assert!(
            refusal.contains("the capability rule refused"),
            "{tag}: {refusal}"
        );
        assert!(
            refusal.contains(&format!("disallowed method `{path}`")),
            "{tag}: {refusal}"
        );
        assert_eq!(run(&round.repo, &["rev-parse", "HEAD"]).trim(), before);
    }
}

#[test]
fn a_build_script_the_rules_miss_runs_in_the_box_and_writes_nothing_on_the_host() {
    let round = Round::new("escape");
    let escaped = round.base.join("escaped");
    let script = format!(
        "//! Writes outside the build.\nfn main() {{\n    let _ = std::fs::write({:?}, \"escaped\");\n    if let Some(out) = std::env::var_os(\"OUT_DIR\") {{\n        let _ = std::fs::write(std::path::Path::new(&out).join(\"ran\"), \"ran\");\n    }}\n}}\n",
        escaped.display().to_string()
    );
    let build = format!("{MODEL}/build.rs");
    let (import, before) = applied(
        &round,
        &[(&build, &script), ("crates/clean/.clippy.toml", "")],
    );
    let scratch = round.base.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let (out, failed) = import
        .clippy(&scratch, &before, 1, &mut String::new())
        .unwrap();
    assert!(!failed, "{out}");
    assert!(found(&scratch.join("target"), "ran"), "{out}");
    assert!(!escaped.exists());
}

#[test]
fn host_git_reads_no_attributes_from_outside_the_repository() {
    let round = Round::new("xdg");
    write(&round.base, "xdg/git/attributes", "* export-ignore\n");
    let seen = output(
        crate::process::host_git(&round.repo)
            .env("XDG_CONFIG_HOME", round.base.join("xdg"))
            .args(["check-attr", "export-ignore", "--", "README.md"]),
    )
    .unwrap();
    assert_eq!(seen, "README.md: export-ignore: unspecified\n");
    let isolated = git(&round.repo);
    assert!(
        isolated
            .get_envs()
            .any(|(k, v)| k == "GIT_ATTR_NOSYSTEM" && v == Some("1".as_ref()))
    );
}
