use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::process::{Lane, git, host_git, output, repo};
use crate::rules;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Implementer,
    Reviewer,
}

#[derive(Deserialize)]
struct Root {
    workspace: Workspace,
}

#[derive(Deserialize)]
struct Workspace {
    resolver: String,
    package: toml::Table,
    dependencies: toml::Table,
    lints: toml::Table,
}

pub struct Export<'a> {
    pub domain: &'a str,
    pub commit: &'a str,
    pub role: Role,
}

fn crate_of(domain: &str) -> String {
    domain.replace('-', "_")
}

pub fn domain_of(krate: &str) -> String {
    krate.replace('_', "-")
}

pub fn lane_name(domain: &str, role: Role) -> String {
    match role {
        Role::Implementer => domain.to_owned(),
        Role::Reviewer => format!("{domain}-review"),
    }
}

/// The mechanisms the models share, which every implementer builds with. `cargo checks
/// mechanisms` holds it to the modules of `types`, and the export refuses a commit without it.
pub const MECHANISMS: &str = "docs/cleanroom/MECHANISMS.md";

pub fn entries(domain: &str, role: Role) -> Vec<String> {
    let mut entries = vec![
        "crates/clean/types".to_owned(),
        format!("crates/clean/{}", crate_of(domain)),
        rules::VECTOR_FILE.to_owned(),
        format!("scenarios/vectors/{domain}.toml"),
        "rust-toolchain.toml".to_owned(),
        "clippy.toml".to_owned(),
        "crates/clean/.clippy.toml".to_owned(),
    ];
    entries.extend(match role {
        Role::Implementer => vec![
            format!("docs/behaviours/{domain}.md"),
            "docs/cleanroom/DESIGN.md".to_owned(),
            MECHANISMS.to_owned(),
            ".agents/skills/implementer/SKILL.md".to_owned(),
        ],
        Role::Reviewer => vec![".agents/skills/blind-reviewer/SKILL.md".to_owned()],
    });
    entries
}

impl Export<'_> {
    pub fn write(&self, brief: &Path) -> Result<String, String> {
        let repo = repo()?;
        let lane = Lane::of(&lane_name(self.domain, self.role))?;
        let brief_text =
            fs::read_to_string(brief).map_err(|e| format!("{}: {e}", brief.display()))?;
        let hits = crate::scan_text(&repo, &brief.display().to_string(), &brief_text)?;
        if !hits.is_empty() {
            return Err(format!(
                "the brief names what the clean room hides:\n{hits}"
            ));
        }
        let sha = output(host_git(&repo).args([
            "rev-parse",
            "--verify",
            &format!("{}^{{commit}}", self.commit),
        ]))?
        .trim()
        .to_owned();
        if lane.export.exists() || lane.dir.exists() {
            return Err(format!(
                "{} or {} exists; remove them or choose another name",
                lane.export.display(),
                lane.dir.display()
            ));
        }
        fs::create_dir_all(&lane.export).map_err(|e| e.to_string())?;
        fs::create_dir_all(&lane.dir).map_err(|e| e.to_string())?;
        fs::write(lane.brief(), brief_text).map_err(|e| e.to_string())?;
        self.copy(&repo, &sha, &lane.export)?;
        self.workspace(&repo, &sha, &lane.export)?;
        if self.role == Role::Reviewer {
            leave_out_spec_readers(&lane.export)?;
        } else {
            fs::write(lane.export.join("CLEANROOM.md"), cleanroom_md(self.domain))
                .map_err(|e| e.to_string())?;
        }
        init(&lane.export)?;
        lane.record_git()?;
        output(git(&lane.export).args(["add", "-A"]))?;
        output(git(&lane.export).args([
            "commit",
            "-q",
            "-m",
            &format!("Clean-room export: {}", self.domain),
        ]))?;
        let root = output(git(&lane.export).args(["rev-parse", "HEAD"]))?;
        fs::write(lane.export_root(), root).map_err(|e| e.to_string())?;
        baseline(&lane)?;
        Ok(format!(
            "EXPORT OK {} from {} into {}\n",
            self.domain,
            sha.get(..9).unwrap_or(&sha),
            lane.export.display()
        ))
    }

    fn copy(&self, repo: &Path, sha: &str, dest: &Path) -> Result<(), String> {
        let mut present = Vec::new();
        for entry in entries(self.domain, self.role) {
            let listed =
                output(host_git(repo).args(["ls-tree", "--name-only", sha, "--", &entry]))?;
            if !listed.trim().is_empty() {
                present.push(entry);
            } else if !entry.starts_with("crates/clean/") {
                return Err(format!("{entry} is not in {sha}"));
            }
        }
        let archive = host_git(repo)
            .args(["archive", "--format=tar", sha, "--"])
            .args(&present)
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let stdout = archive.stdout.ok_or("git archive gave no output")?;
        let status = Command::new("tar")
            .args(["-x", "-m", "-C"])
            .arg(dest)
            .stdin(stdout)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("git archive of {sha} didn't unpack"))
        }
    }

    fn workspace(&self, repo: &Path, sha: &str, dest: &Path) -> Result<(), String> {
        let model = crate_of(self.domain);
        manifest(repo, sha, &["types".to_owned(), model.clone()], dest)?;
        scaffold(
            dest,
            "types",
            "The domain types the clean models share",
            "[dependencies]\n",
        )?;
        scaffold(
            dest,
            &model,
            &format!("The {} model, built from its behaviour spec", self.domain),
            "[dependencies]\ntypes = { path = \"../types\" }\nenum-map.workspace = true\n\n[dev-dependencies]\nserde = { workspace = true, features = [\"derive\"] }\ntoml.workspace = true\nvector_file = { path = \"../../vector_file\" }\n",
        )?;
        write(dest, ".gitignore", "/target\n/vendor\n")?;
        vendor(repo, sha, dest)
    }
}

/// Writes DEST's root manifest: a workspace of the clean crates MEMBERS with the repository's
/// workspace settings at SHA and only the allow-listed registry dependencies.
pub fn manifest(repo: &Path, sha: &str, members: &[String], dest: &Path) -> Result<(), String> {
    let show = |path: &str| output(host_git(repo).args(["show", &format!("{sha}:{path}")]));
    let root: Root = toml::from_str(&show("Cargo.toml")?).map_err(|e| e.to_string())?;
    let ws = root.workspace;
    let approved = show("tools/cleanroom/allowed_deps.txt")?;
    let mut dependencies = toml::Table::new();
    for name in approved
        .lines()
        .filter_map(|l| l.split('#').next()?.split_whitespace().next())
    {
        let version = ws
            .dependencies
            .get(name)
            .ok_or_else(|| format!("{name} is approved but not a workspace dependency"))?;
        dependencies.insert(name.to_owned(), version.clone());
    }
    let mut workspace = toml::Table::new();
    workspace.insert("resolver".to_owned(), ws.resolver.into());
    workspace.insert(
        "members".to_owned(),
        members
            .iter()
            .map(|m| format!("crates/clean/{m}"))
            .collect::<Vec<_>>()
            .into(),
    );
    workspace.insert("package".to_owned(), ws.package.into());
    workspace.insert("dependencies".to_owned(), dependencies.into());
    workspace.insert("lints".to_owned(), ws.lints.into());
    let mut root = toml::Table::new();
    root.insert("workspace".to_owned(), workspace.into());
    write(
        dest,
        "Cargo.toml",
        &toml::to_string(&root).map_err(|e| e.to_string())?,
    )
}

/// Gives DEST, whose manifests are written, the repository's lock at SHA trimmed to its
/// workspace, the registry crates it locks in `vendor/`, and a cargo configuration that builds
/// offline from them alone. Cargo reads manifests here and runs nothing it builds.
pub fn vendor(repo: &Path, sha: &str, dest: &Path) -> Result<(), String> {
    write(
        dest,
        "Cargo.lock",
        &output(host_git(repo).args(["show", &format!("{sha}:Cargo.lock")]))?,
    )?;
    output(Command::new("cargo").current_dir(dest).args([
        "metadata",
        "-q",
        "--format-version",
        "1",
    ]))?;
    let mut config = "[net]\noffline = true\n".to_owned();
    let lock = fs::read_to_string(dest.join("Cargo.lock")).map_err(|e| e.to_string())?;
    if lock.contains("source = \"registry+") {
        output(Command::new("cargo").current_dir(dest).args([
            "vendor",
            "-q",
            "--locked",
            "vendor/crates-io",
        ]))?;
        config.push_str(
            "\n[source.crates-io]\nreplace-with = \"vendored\"\n\n[source.vendored]\ndirectory = \"vendor/crates-io\"\n",
        );
    }
    write(dest, ".cargo/config.toml", &config)
}

/// The export's git, with the `info` and `hooks` folders the box mounts read-only, and a
/// configuration that never packs on its own: an automatic gc writes `packed-refs` and `gc.log`,
/// which the import refuses.
pub fn init(export: &Path) -> Result<(), String> {
    output(git(export).args(["init", "-q", "--template=", "-b", "main"]))?;
    for folder in ["info", "hooks"] {
        fs::create_dir_all(export.join(".git").join(folder)).map_err(|e| e.to_string())?;
    }
    output(git(export).args(["config", "gc.auto", "0"]))?;
    output(git(export).args(["config", "maintenance.auto", "false"]))?;
    Ok(())
}

/// Copies the export's objects, just committed, to the lane's baseline, before any session
/// can change them.
pub fn baseline(lane: &Lane) -> Result<(), String> {
    output(
        git(Path::new("."))
            .args(["init", "-q", "--bare", "--template="])
            .arg(lane.baseline()),
    )?;
    crate::import::copy_files(
        &lane.export.join(".git/objects"),
        &lane.baseline().join("objects"),
    )
}

fn write(dest: &Path, path: &str, text: &str) -> Result<(), String> {
    let target = dest.join(path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(&target, text).map_err(|e| format!("{}: {e}", target.display()))
}

fn scaffold(dest: &Path, name: &str, description: &str, deps: &str) -> Result<(), String> {
    let folder = format!("crates/clean/{name}");
    if dest.join(&folder).join("Cargo.toml").exists() {
        return Ok(());
    }
    write(
        dest,
        &format!("{folder}/Cargo.toml"),
        &format!(
            "[package]\nname = \"{name}\"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\npublish.workspace = true\ndescription = \"{description}\"\n\n{deps}\n[lib]\ndoctest = false\n\n[lints]\nworkspace = true\n"
        ),
    )?;
    write(
        dest,
        &format!("{folder}/src/lib.rs"),
        &format!("{}//! {description}.\n", rules::DOCTEST_GUARD),
    )
}

/// Leaves every file that reads docs/ out of the review copy, and refuses when that would leave
/// the reviewer no test target running the crate's vectors.
fn leave_out_spec_readers(dest: &Path) -> Result<(), String> {
    let clean = dest.join("crates/clean");
    for krate in fs::read_dir(&clean).map_err(|e| e.to_string())? {
        let krate = krate.map_err(|e| e.to_string())?.path();
        let manifest = fs::read_to_string(krate.join("Cargo.toml")).unwrap_or_default();
        let mut left_out = Vec::new();
        for dir in ["src", "tests"] {
            let mut files = Vec::new();
            rules::rust_files(&krate.join(dir), &mut files)?;
            for file in files {
                let text = fs::read_to_string(&file).map_err(|e| e.to_string())?;
                if !rules::reads_docs(&text) {
                    continue;
                }
                let name = file
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if dir == "src" || manifest.contains(&format!("tests/{name}")) {
                    return Err(format!(
                        "{} reads docs/ and can't be left out of a code-only copy",
                        file.display()
                    ));
                }
                left_out.push(file);
            }
        }
        let (runs_vectors, kept_runs_vectors) = vector_targets(&krate.join("tests"), &left_out)?;
        if runs_vectors && !kept_runs_vectors {
            return Err(format!(
                "{}: every test target that runs vectors reads docs/, so leaving them out would \
                 hide the vector test from the blind review: move the spec check into \
                 tests/spec.rs",
                krate.display()
            ));
        }
        for file in left_out {
            fs::remove_file(&file).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Whether any test target in `tests` calls `vector_file::read`, and whether any target outside
/// `left_out` does. A target is `tests/<name>.rs`, with the folders `tests/<name>/` and those of
/// the modules it declares, or `tests/<name>/main.rs` with its folder.
fn vector_targets(tests: &Path, left_out: &[PathBuf]) -> Result<(bool, bool), String> {
    let mut paths = Vec::new();
    rules::rust_files(tests, &mut paths)?;
    let mut files = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        files.push((path, text));
    }
    let (mut runs, mut kept_runs) = (false, false);
    for (root, text) in &files {
        let relative = root.strip_prefix(tests).map_err(|e| e.to_string())?;
        let parts: Vec<_> = relative.iter().map(|p| p.to_string_lossy()).collect();
        let folders = match parts.as_slice() {
            [file] => {
                let mut folders = rules::file_modules(text);
                folders.push(file.trim_end_matches(".rs").to_owned());
                folders
            }
            [folder, main] if main == "main.rs" => vec![folder.to_string()],
            _ => continue,
        };
        let reaches = |path: &Path| {
            path == root
                || folders.iter().any(|folder| {
                    path.starts_with(tests.join(folder))
                        || path == tests.join(format!("{folder}.rs"))
                })
        };
        let target_runs = files
            .iter()
            .any(|(path, text)| reaches(path) && rules::reads_vectors(text));
        runs |= target_runs;
        kept_runs |= target_runs && !left_out.contains(root);
    }
    Ok((runs, kept_runs))
}

fn cleanroom_md(domain: &str) -> String {
    let model = crate_of(domain);
    format!(
        "# Clean room: {domain}

This repository is everything you may read. Build the {domain} model from
`docs/behaviours/{domain}.md` and `scenarios/vectors/{domain}.toml` alone; the rules are in
`docs/cleanroom/DESIGN.md` and `.agents/skills/implementer/SKILL.md`. Use nothing you remember
about how the original game is programmed (its code, memory layout, disassemblies or annotated
listings); if you recognise something from such a source, report it.

- Build with the mechanisms the models share, which `docs/cleanroom/MECHANISMS.md` lists with
  their modules in `crates/clean/types`. Where the spec states rows of one, your model passes
  those rows to it. Where your model needs a shape that one of them has, it uses that one, and
  your report names what it couldn't say.

- Write the model in `crates/clean/{model}` and the types it shares in `crates/clean/types`.
  They depend on each other, std and the registry crates their manifests name. The manifests
  are not yours to edit: if a widely used crate would model the domain better, ask for it in
  your report. Cargo works offline here.
- The spec is the catalogue: write no catalogue module. Write the test target
  `tests/spec.rs`, which holds the spec to its vectors with `vector_file::spec::check`, as
  DESIGN.md's \"Behaviours are named and switchable\" shows.
- Check with `cleanroom test`. It runs the code rules of DESIGN.md, the name scan on the files
  you changed, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo test --workspace`, and passes only when all of them do. A name hit is a word the
  original's code uses: reword it in the player's terms.
- Commit only the two crates' Rust files under `src/` and `tests/`, each message ending with
  the trailer `Role: implementer`. Anything else is refused on import.
- Report a gap you can't explain, with the vector, the field, the expected and actual values and
  the spec entry you suspect.
"
    )
}

#[cfg(test)]
mod tests;
