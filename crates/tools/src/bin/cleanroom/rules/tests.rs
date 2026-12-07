use std::fs;
use std::path::{Path, PathBuf};

use super::{Policy, check};

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

fn tags(root: &Path) -> Vec<String> {
    let policy = Policy::load(repo()).unwrap();
    check(root, &policy)
        .unwrap()
        .into_iter()
        .map(|f| f.to_string())
        .collect()
}

#[test]
fn the_clean_fixture_passes() {
    let found = tags(&repo().join("tools/cleanroom/rule_fixtures/clean"));
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn every_other_fixture_is_refused_by_its_tag() {
    let mut count = 0;
    for entry in fs::read_dir(repo().join("tools/cleanroom/rule_fixtures")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let Some((tag, _)) = name.split_once("__") else {
            continue;
        };
        count += 1;
        let found = tags(&path);
        assert!(
            found.iter().any(|f| f.contains(&format!(": {tag}: "))),
            "{name}: {found:#?}"
        );
    }
    assert!(count > 70, "{count} fixtures");
}

struct Workspace(PathBuf);

impl Workspace {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("cleanroom-rules-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(&repo().join("tools/cleanroom/rule_fixtures/clean"), &dir);
        Self(dir)
    }

    fn workspace(&self, deps: &str) -> &Self {
        fs::write(
            self.0.join("Cargo.toml"),
            format!(
                "[workspace.package]\nedition = \"2024\"\n\n[workspace.dependencies]\n{deps}\n"
            ),
        )
        .unwrap();
        self
    }

    fn member(&self, section: &str, deps: &str, package: &str) -> &Self {
        fs::write(
            self.0.join("crates/clean/demo/Cargo.toml"),
            format!(
                "[package]\nname = \"demo\"\nedition.workspace = true\n{package}\n\n[lib]\ndoctest = false\n\n[lints]\nworkspace = true\n\n[{section}]\n{deps}\n"
            ),
        )
        .unwrap();
        self
    }

    fn refuses(&self, tag: &str) {
        let found = tags(&self.0);
        assert!(
            found.iter().any(|f| f.contains(&format!(": {tag}: "))),
            "{found:#?}"
        );
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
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

fn pinned(name: &str) -> String {
    fs::read_to_string(repo().join("Cargo.toml"))
        .unwrap()
        .lines()
        .find(|l| l.starts_with(&format!("{name} = ")))
        .unwrap()
        .to_owned()
}

#[test]
fn an_inherited_dependency_takes_its_version_and_features_from_the_workspace() {
    let ws = Workspace::new("inherit");
    ws.workspace(&pinned("serde")).member(
        "dependencies",
        "serde = { workspace = true, features = [\"derive\"] }",
        "",
    );
    assert_eq!(tags(&ws.0), Vec::<String>::new());
    ws.workspace("serde = \"=0.0.1\"").refuses("dep-registry");
    let version = pinned("serde");
    let version = version.split_once("= ").unwrap().1;
    ws.workspace(&format!(
        "serde = {{ version = {version}, features = ['rc'] }}"
    ))
    .refuses("dep-registry");
    ws.workspace(&pinned("serde"))
        .member(
            "dependencies",
            "serde = { workspace = true, features = [\"rc\"] }",
            "",
        )
        .refuses("dep-registry");
    ws.member(
        "dependencies",
        "serde.workspace = true",
        "workspace = \"../..\"",
    )
    .refuses("dep-workspace");
    ws.member("dependencies", "toml.workspace = true", "")
        .workspace(&pinned("toml"))
        .refuses("dep-registry");
    ws.workspace("toml = { version = \"=1\", registry = \"other\" }")
        .refuses("dep-git");
    ws.workspace("toml = {").refuses("manifest");
}

#[test]
fn a_test_that_includes_the_spec_reads_docs() {
    assert!(super::reads_docs(
        "const SPEC: &str = include_str!(\"../../../../docs/behaviours/demo.md\");"
    ));
    assert!(!super::reads_docs(
        "const V: &str = include_str!(\"../../../../scenarios/vectors/demo.toml\"); // docs/"
    ));
}

#[test]
fn a_test_that_calls_the_vector_reader_reads_vectors() {
    assert!(super::reads_vectors(
        "let file = vector_file::read(\"demo\").unwrap();"
    ));
    assert!(super::reads_vectors("use vector_file::read;"));
    assert!(!super::reads_vectors(
        "// vector_file::read(\"demo\")\nconst V: &str = \"vector_file::read\";"
    ));
}

#[test]
fn a_file_module_is_a_mod_without_a_body() {
    assert_eq!(
        super::file_modules("mod support;\nmod inline { mod cannon; }\n// mod note;"),
        ["support", "cannon"]
    );
}

fn capability(name: &str, source: &str) -> String {
    let dir = std::env::temp_dir().join(format!(
        "cleanroom-capability-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"probe\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(dir.join("src/text.rs"), "\"text\"\n").unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        format!(
            "#![forbid(clippy::disallowed_macros, clippy::disallowed_methods, clippy::disallowed_types)]\n{source}"
        ),
    )
    .unwrap();
    let out = std::process::Command::new("cargo")
        .current_dir(&dir)
        .env("CLIPPY_CONF_DIR", repo().join("crates/clean"))
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .args(["clippy", "--offline", "-q"])
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn the_capability_rule_refuses_unix_sockets_symlinks_and_raw_descriptors() {
    let found = capability(
        "sockets",
        "pub fn reach() {\n\
         let _ = std::os::unix::net::UnixStream::connect(\"/var/run/docker.sock\");\n\
         let _ = std::os::unix::net::UnixListener::bind(\"/tmp/a\");\n\
         let _ = std::os::unix::net::UnixDatagram::unbound();\n\
         let _ = std::os::unix::fs::symlink(\"/\", \"/tmp/b\");\n\
         let _ = std::fs::soft_link(\"/\", \"/tmp/c\");\n\
         let _ = std::os::unix::fs::chown(\"/tmp/d\", Some(0), None);\n\
         let _ = std::os::unix::fs::lchown(\"/tmp/e\", None, Some(0));\n\
         }\n\
         pub fn adopt<T: std::os::fd::FromRawFd>() -> T {\n\
         unsafe { T::from_raw_fd(3) }\n\
         }\n",
    );
    for path in [
        "type `std::os::unix::net::UnixStream`",
        "type `std::os::unix::net::UnixListener`",
        "type `std::os::unix::net::UnixDatagram`",
        "method `std::os::unix::fs::symlink`",
        "method `std::fs::soft_link`",
        "method `std::os::unix::fs::chown`",
        "method `std::os::unix::fs::lchown`",
        "type `std::os::fd::FromRawFd`",
    ] {
        assert!(
            found.contains(&format!("disallowed {path}")),
            "{path}: {found}"
        );
    }
}

#[test]
fn a_model_entry_names_its_crate_or_takes_its_own_name() {
    let crates = super::housed(
        "[[model]]\nname = \"demo-one\"\n\n[[model]]\nname = \"demo-two\"\ncrate = \"area\"\n\n\
         [[model]]\nname = \"demo-three\"\ncrate = \"area\"\n\n[[domain]]\nid = \"D\"\n",
    )
    .unwrap();
    assert_eq!(crates["demo_one"], ["demo-one"]);
    assert_eq!(crates["area"], ["demo-two", "demo-three"]);
    assert!(super::housed("[[model]]\ncrate = \"area\"\n").is_err());
}

#[test]
fn a_domain_s_area_crate_is_its_model_entry_s() {
    let plan =
        "[[model]]\nname = \"demo-one\"\n\n[[model]]\nname = \"demo-two\"\ncrate = \"area\"\n";
    assert_eq!(super::area_crate(plan, "demo-one").unwrap(), "demo_one");
    assert_eq!(super::area_crate(plan, "demo-two").unwrap(), "area");
    let missing = super::area_crate(plan, "demo-three").unwrap_err();
    assert!(missing.contains("no [[model]] entry"), "{missing}");
    let trunk = fs::read_to_string(repo().join(super::PLAN)).unwrap();
    assert_eq!(
        super::area_crate(&trunk, "samus-movement").unwrap(),
        "player"
    );
}

fn edge(dependent: &str, target: &str) -> super::Edge {
    super::Edge {
        dependent: dependent.to_owned(),
        target: target.to_owned(),
    }
}

#[test]
fn the_dependencies_are_the_paths_to_other_clean_crates_and_the_vector_reader() {
    let ws = Workspace::new("edges");
    ws.member(
        "dependencies",
        "types = { path = \"../types\" }\nown = { path = \".\" }\ngame = { path = \"../../game\" }\n\n\
         [dev-dependencies]\nvector_file = { path = \"../../vector_file\" }\n\n\
         [target.'cfg(unix)'.dependencies]\nrender = { path = \"../render\" }",
        "",
    );
    let edges = super::dependencies(&ws.0).unwrap();
    let want = [
        edge("demo", "render"),
        edge("demo", "types"),
        edge("demo", "vector_file"),
    ];
    assert_eq!(edges.into_iter().collect::<Vec<_>>(), want);
    let found = tags(&ws.0);
    let outside: Vec<&String> = found
        .iter()
        .filter(|f| f.contains(": dep-path: "))
        .collect();
    assert_eq!(outside.len(), 2, "{found:#?}");
    assert!(
        outside.iter().any(|f| f.contains("\"../../game\"")),
        "{found:#?}"
    );
    assert!(outside.iter().any(|f| f.contains("\".\"")), "{found:#?}");
}

#[test]
fn a_dependency_needs_its_target_s_deny_row_to_list_the_dependent() {
    let deny = "[graph]\nall-features = true\n\n[bans]\ndeny = [\n  \
                { crate = \"types\", wrappers = [\"demo\"], reason = \"r\" },\n  \
                { crate = \"render\", wrappers = [\"game\"] },\n]\n";
    let edges = std::collections::BTreeSet::from([edge("demo", "render"), edge("demo", "types")]);
    assert_eq!(
        super::missing_rows(deny, &edges).unwrap(),
        [edge("demo", "render")]
    );
    let unknown = std::collections::BTreeSet::from([edge("demo", "world_fog")]);
    assert!(super::missing_rows(deny, &unknown).is_err());
}

#[test]
fn the_trunk_s_deny_rows_follow_its_clean_crates_dependencies() {
    let deny = fs::read_to_string(repo().join(super::DENY)).unwrap();
    let edges = super::dependencies(repo()).unwrap();
    assert!(edges.len() > 20, "{} edges", edges.len());
    assert_eq!(super::missing_rows(&deny, &edges).unwrap(), []);
}

#[test]
fn a_crate_reads_the_spec_and_vectors_of_each_domain_it_holds() {
    let ws = Workspace::new("housed");
    let spec = fs::read_to_string(ws.0.join("crates/clean/demo/tests/spec.rs")).unwrap();
    fs::write(
        ws.0.join("crates/clean/demo/tests/other_spec.rs"),
        spec.replace("demo", "other"),
    )
    .unwrap();
    let mut policy = Policy::load(repo()).unwrap();
    let found = |policy: &Policy| -> Vec<String> {
        check(&ws.0, policy)
            .unwrap()
            .into_iter()
            .map(|f| f.to_string())
            .collect()
    };
    let refused = found(&policy);
    assert!(refused.iter().any(|f| f.contains(": include-path: ")));
    assert!(refused.iter().any(|f| f.contains(": vector-read: ")));
    policy.housed.insert(
        "demo".to_owned(),
        vec!["demo".to_owned(), "other".to_owned()],
    );
    assert_eq!(found(&policy), Vec::<String>::new());
    policy
        .housed
        .insert("demo".to_owned(), vec!["other".to_owned()]);
    assert!(found(&policy).iter().any(|f| f.contains(": vector-read: ")));
}
