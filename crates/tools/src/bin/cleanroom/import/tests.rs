use std::fs;
use std::path::{Path, PathBuf};

use std::collections::BTreeSet;

use super::{
    Import, Mirror, READ_BY_CLEAN_CRATES, add_wrappers, git_breaches, parameter_entries, refused,
    run_at,
};
use crate::process::{Lane, git, output};
use crate::rules::{self, Edge};

const MODEL: &str = "crates/clean/world_haze";
const CRATES: [&str; 3] = ["player", "types", "world_haze"];

fn crates() -> Vec<String> {
    CRATES.map(str::to_owned).to_vec()
}

#[test]
fn a_patch_may_touch_only_the_sources_and_manifests_of_the_existing_clean_crates() {
    for path in [
        "crates/clean/types/src/lib.rs",
        "crates/clean/types/Cargo.toml",
        "crates/clean/world_haze/Cargo.toml",
        "crates/clean/world_haze/src/lib.rs",
        "crates/clean/world_haze/src/motion/step.rs",
        "crates/clean/world_haze/tests/vectors.rs",
        "crates/clean/player/src/movement.rs",
        "crates/clean/player/Cargo.toml",
    ] {
        assert_eq!(refused(path, &crates()), None, "{path}");
    }
    for path in [
        "crates/clean/world_hazel/src/lib.rs",
        "crates/clean/world_hazel/Cargo.toml",
        "crates/clean/.clippy.toml",
        "crates/clean/Cargo.toml",
        "crates/clean/.hidden/src/lib.rs",
        "crates/cleaner/types/src/lib.rs",
        "crates/game/src/lib.rs",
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
        assert!(refused(path, &crates()).is_some(), "{path}");
    }
}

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
        write(&repo, rules::PLAN, "[[model]]\nname = \"world-haze\"\n");
        for krate in ["types", "world_haze"] {
            write(
                &repo,
                &format!("crates/clean/{krate}/Cargo.toml"),
                &format!("[package]\nname = \"{krate}\"\n"),
            );
        }
        run(&repo, &["add", "-A"]);
        run(&repo, &["commit", "-q", "-m", "lane"]);
        Self { base, lane, repo }
    }

    fn commit(&self, message: &str) {
        run(&self.lane.export, &["add", "-A"]);
        run(&self.lane.export, &["commit", "-q", "-m", message]);
    }

    fn import(&self) -> Import {
        let root = run(&self.lane.export, &["rev-list", "--max-parents=0", "HEAD"]);
        Import {
            repo: self.repo.clone(),
            domain: "world-haze".to_owned(),
            crates: crates(),
            mirror: Mirror::of(&self.lane, &self.base.join("mirror.git"), 1024).unwrap(),
            root: root.trim().to_owned(),
        }
    }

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
fn the_import_refuses_a_new_crate() {
    let round = Round::new("new-crate");
    write(
        &round.lane.export,
        "crates/clean/world_fog/src/lib.rs",
        "//! A crate.\n",
    );
    round.commit(TRAILER);
    let refusal = round.refusal();
    assert!(
        refusal.contains("crates/clean/world_fog/src/lib.rs is in no existing clean crate"),
        "{refusal}"
    );
}

#[test]
fn the_import_refuses_a_domain_with_no_model_entry() {
    let round = Round::new("unplanned");
    write(
        &round.lane.export,
        &format!("{MODEL}/src/lib.rs"),
        "//! Changed.\n",
    );
    round.commit(TRAILER);
    write(
        &round.repo,
        rules::PLAN,
        "[[model]]\nname = \"world-quake\"\n",
    );
    run(&round.repo, &["commit", "-q", "-am", "plan"]);
    let refusal = run_at(&round.repo, &round.lane, "world-haze").unwrap_err();
    assert!(refusal.contains("no [[model]] entry"), "{refusal}");
}

#[test]
fn the_import_takes_commits_to_a_neighbouring_clean_crate() {
    let round = Round::new("neighbour");
    write(
        &round.lane.export,
        "crates/clean/types/src/lib.rs",
        "//! Extended.\n",
    );
    write(
        &round.lane.export,
        &format!("{MODEL}/src/lib.rs"),
        "//! Changed.\n",
    );
    round.commit(TRAILER);
    let import = round.import();
    let mut out = String::new();
    assert_eq!(import.commits(&mut out).unwrap(), 1, "{out}");
    assert_eq!(out, "");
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
        "hidden.rs export-ignore\n",
    );
    write(
        &round.lane.export,
        &format!("{MODEL}/src/hidden.rs"),
        "include!(\"other.rs\");\n",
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
        crates: crates(),
        mirror,
        root: String::new(),
    };
    let mut out = String::new();
    let refusal = import
        .rules(&round.base.join("head"), &mut out)
        .unwrap_err();
    assert!(refusal.contains("src/hidden.rs: include-path"), "{refusal}");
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
    write(
        &round.repo,
        &format!("{MODEL}/src/extra.rs"),
        "include!(\"other.rs\");\n",
    );
    run(&round.repo, &["add", "-A"]);
    run(&round.repo, &["commit", "-q", "-m", "applied"]);
    let applied = run(&round.repo, &["rev-parse", "HEAD"]);
    let import = Import {
        repo: round.repo.clone(),
        domain: "world-haze".to_owned(),
        crates: crates(),
        mirror: Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap(),
        root: String::new(),
    };
    let mut out = String::new();
    let _ = applied;
    let refusal = import.applied(before.trim(), &mut out).unwrap_err();
    assert!(refusal.contains("src/extra.rs: include-path"), "{refusal}");
    assert_eq!(run(&round.repo, &["rev-parse", "HEAD"]), before);
}

#[test]
fn the_parameter_entries_are_the_headings_whose_switch_is_a_parameter() {
    let spec = "### Drifts (rule)\n- switch: none\n\n### Thickens\n- switch: **Parameter** depth\n\n### Fades\n- switch: parameter\n- switch: parameter\n### Lone\n";
    assert_eq!(parameter_entries(spec), ["Thickens", "Fades"]);
}

const DENY_RULES: &str = "[bans]\ndeny = [\n  { crate = \"types\", wrappers = [\"game\", \"world_quake\"] },\n  { crate = \"world_quake\", wrappers = [\"game\", \"verify\"] },\n  { crate = \"vector_file\", wrappers = [\"world_quake\"] },\n]\n";

fn trunk(path: &str) -> String {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap();
    fs::read_to_string(repo.join(path)).unwrap()
}

fn edge(dependent: &str, target: &str) -> Edge {
    Edge {
        dependent: dependent.to_owned(),
        target: target.to_owned(),
    }
}

#[test]
fn a_new_dependency_extends_its_target_s_deny_row_and_nothing_else() {
    let before = trunk(rules::DENY);
    let edges = BTreeSet::from([edge("camera", "render"), edge("camera", "types")]);
    let missing = rules::missing_rows(&before, &edges).unwrap();
    assert_eq!(missing, [edge("camera", "render")]);
    let after = add_wrappers(&before, &edges).unwrap();
    assert_eq!(rules::missing_rows(&after, &edges).unwrap(), []);
    let (old, new): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    assert_eq!(old.len(), new.len());
    let changed: Vec<(&&str, &&str)> = old.iter().zip(&new).filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    let (was, now) = changed[0];
    assert!(was.contains("crate = \"render\""), "{was}");
    assert!(now.contains("\"scenes\", \"camera\"]"), "{now}");
    assert_eq!(add_wrappers(&after, &edges).unwrap(), after);
    let unknown = BTreeSet::from([edge("camera", "world_fog")]);
    assert!(add_wrappers(&before, &unknown).is_err());
}

#[test]
fn an_area_crate_s_extended_row_says_a_clean_crate_reads_it() {
    #[derive(serde::Deserialize)]
    struct Deny {
        bans: Bans,
    }
    #[derive(serde::Deserialize)]
    struct Bans {
        deny: Vec<Row>,
    }
    #[derive(serde::Deserialize)]
    struct Row {
        #[serde(rename = "crate")]
        name: String,
        #[serde(default)]
        reason: String,
    }
    let reason = |text: &str, target: &str| -> String {
        toml::from_str::<Deny>(text)
            .unwrap()
            .bans
            .deny
            .into_iter()
            .find(|row| row.name == target)
            .map(|row| row.reason)
            .unwrap_or_default()
    };
    let before = trunk(rules::DENY);
    let edges = BTreeSet::from([edge("hud", "camera"), edge("shared_random", "types")]);
    let after = add_wrappers(&before, &edges).unwrap();
    let was = reason(&before, "camera");
    let said = if was.contains(READ_BY_CLEAN_CRATES) {
        was
    } else {
        format!("{READ_BY_CLEAN_CRATES}; {was}")
    };
    assert_eq!(reason(&after, "camera"), said);
    assert_eq!(reason(&after, "types"), reason(&before, "types"));
    assert_eq!(add_wrappers(&after, &edges).unwrap(), after);
    let bare = add_wrappers(DENY_RULES, &BTreeSet::from([edge("hud", "world_quake")])).unwrap();
    assert_eq!(reason(&bare, "world_quake"), READ_BY_CLEAN_CRATES);
}

#[test]
fn the_import_commits_the_deny_rows_and_lock_a_round_s_dependencies_need() {
    let round = Round::new("deny");
    write(
        &round.repo,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/clean/*\"]\nresolver = \"3\"\n\n\
         [workspace.package]\nversion = \"0.0.0\"\nedition = \"2024\"\nlicense = \"MIT\"\n\
         publish = false\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n",
    );
    write(&round.repo, rules::DENY, DENY_RULES);
    for krate in ["types", "world_haze", "../vector_file"] {
        let name = krate.trim_start_matches("../");
        write(
            &round.repo,
            &format!("crates/clean/{krate}/Cargo.toml"),
            &manifest(name),
        );
        write(
            &round.repo,
            &format!("crates/clean/{krate}/src/lib.rs"),
            "//! A crate.\n",
        );
    }
    run(&round.repo, &["add", "-A"]);
    run(&round.repo, &["commit", "-q", "-m", "trusted"]);
    let import = round.import();
    let mut first = String::new();
    import.follow_manifests(&mut first).unwrap();
    let trusted = run(&round.repo, &["rev-parse", "HEAD"]);
    assert_eq!(
        run(&round.repo, &["show", "--name-only", "--format=", "HEAD"]),
        "Cargo.lock\n"
    );
    let depends = manifest("world_haze").replace(
        "[lib]",
        "[dependencies]\ntypes = { path = \"../types\" }\n\n[dev-dependencies]\nvector_file = { path = \"../../vector_file\" }\n\n[lib]",
    );
    write(&round.repo, &format!("{MODEL}/Cargo.toml"), &depends);
    run(&round.repo, &["commit", "-q", "-am", "applied"]);
    let mut out = String::new();
    import.follow_manifests(&mut out).unwrap();
    assert_eq!(run(&round.repo, &["status", "--porcelain"]), "");
    assert_eq!(
        run(&round.repo, &["show", "--name-only", "--format=", "HEAD"]),
        "Cargo.lock\ndeny.toml\n"
    );
    assert_ne!(run(&round.repo, &["rev-parse", "HEAD"]), trusted);
    let deny = fs::read_to_string(round.repo.join(rules::DENY)).unwrap();
    let edges = rules::dependencies(&round.repo).unwrap();
    assert_eq!(
        edges,
        BTreeSet::from([
            edge("world_haze", "types"),
            edge("world_haze", "vector_file")
        ])
    );
    assert_eq!(rules::missing_rows(&deny, &edges).unwrap(), []);
    assert!(
        out.contains("add `types` to the \"world_haze\" row of crates/README.md"),
        "{out}"
    );
    let lock = fs::read_to_string(round.repo.join("Cargo.lock")).unwrap();
    assert!(lock.contains("\"types\""), "{lock}");
    let head = run(&round.repo, &["rev-parse", "HEAD"]);
    let mut again = String::new();
    import.follow_manifests(&mut again).unwrap();
    assert_eq!(again, "");
    assert_eq!(run(&round.repo, &["rev-parse", "HEAD"]), head);
}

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
        crates: crates(),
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

#[test]
fn an_import_the_box_cannot_lint_says_what_it_did_and_why_it_stopped() {
    let round = Round::new("nobox");
    let before = run(&round.repo, &["rev-parse", "HEAD"]).trim().to_owned();
    write(
        &round.repo,
        &format!("{MODEL}/src/lib.rs"),
        "//! A crate.\n",
    );
    run(&round.repo, &["add", "-A"]);
    run(&round.repo, &["commit", "-q", "-m", "applied"]);
    let scratch = round.base.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let mut out = "import: the code rules pass\n".to_owned();
    let stopped = round
        .import()
        .clippy(&scratch, &before, 1, &mut out)
        .expect_err("the repository holds no relay to make the box's image");
    assert!(
        stopped.starts_with("import: the code rules pass\n"),
        "{stopped}"
    );
    assert_eq!(run(&round.repo, &["rev-parse", "HEAD"]).trim(), before);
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
