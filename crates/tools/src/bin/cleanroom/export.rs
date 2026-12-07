use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::process::{Lane, git, host_git, output, repo};
use crate::rules;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Implementer,
    Reviewer,
}

#[derive(Deserialize, Serialize)]
struct Root<W> {
    workspace: W,
}

#[derive(Deserialize)]
struct Workspace {
    resolver: String,
    package: Package,
    dependencies: BTreeMap<String, Dependency>,
    lints: BTreeMap<String, BTreeMap<String, Lint>>,
}

#[derive(Serialize)]
struct Exported<'a> {
    dependencies: BTreeMap<&'a str, &'a Dependency>,
    lints: &'a BTreeMap<String, BTreeMap<String, Lint>>,
    members: Vec<String>,
    package: &'a Package,
    resolver: &'a str,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Package {
    edition: String,
    license: String,
    publish: bool,
    version: String,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Dependency {
    Version(String),
    Detailed {
        #[serde(rename = "default-features", skip_serializing_if = "Option::is_none")]
        default_features: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        features: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        package: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Level {
    Allow,
    Expect,
    Warn,
    Deny,
    Forbid,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Lint {
    Level(Level),
    Prioritised {
        level: Level,
        #[serde(skip_serializing_if = "Option::is_none")]
        priority: Option<i64>,
    },
}

pub struct Export<'a> {
    pub domain: &'a str,
    pub commit: &'a str,
    pub role: Role,
}

pub fn lane_name(domain: &str, role: Role) -> String {
    match role {
        Role::Implementer => domain.to_owned(),
        Role::Reviewer => format!("{domain}-review"),
    }
}

pub const MECHANISMS: &str = "docs/cleanroom/MECHANISMS.md";
pub const CLEAN: &str = "crates/clean";
const SPECS: &str = "docs/behaviours/";
const VECTORS: &str = "scenarios/vectors/";

pub fn entries(role: Role) -> Vec<&'static str> {
    let mut entries = vec![
        CLEAN,
        rules::VECTOR_FILE,
        "scenarios/vectors",
        "rust-toolchain.toml",
        "clippy.toml",
    ];
    entries.extend(match role {
        Role::Implementer => vec![
            "docs/behaviours",
            "docs/cleanroom/DESIGN.md",
            MECHANISMS,
            ".agents/skills/implementer/SKILL.md",
        ],
        Role::Reviewer => vec![".agents/skills/blind-reviewer/SKILL.md"],
    });
    entries
}

fn carried(path: &str) -> bool {
    if let Some(name) = path.strip_prefix(SPECS) {
        return name
            .strip_suffix(".md")
            .is_some_and(|stem| !stem.is_empty() && !stem.contains(['.', '/']));
    }
    if let Some(name) = path.strip_prefix(VECTORS) {
        return name
            .strip_suffix(".toml")
            .is_some_and(|stem| !stem.is_empty() && !stem.contains('/'));
    }
    true
}

pub fn carried_files(listing: &str) -> Vec<String> {
    listing
        .split('\0')
        .filter(|path| !path.is_empty() && carried(path))
        .map(str::to_owned)
        .collect()
}

pub fn clean_crates(root: &Path) -> Result<Vec<String>, String> {
    let clean = root.join(CLEAN);
    let mut crates = Vec::new();
    for entry in fs::read_dir(&clean).map_err(|e| format!("{}: {e}", clean.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.join("Cargo.toml").is_file()
            && let Some(name) = path.file_name()
        {
            crates.push(name.to_string_lossy().into_owned());
        }
    }
    crates.sort();
    Ok(crates)
}

pub fn area_of(repo: &Path, sha: &str, domain: &str) -> Result<String, String> {
    let plan = output(host_git(repo).args(["show", &format!("{sha}:{}", rules::PLAN)]))?;
    let krate = rules::area_crate(&plan, domain)?;
    if krate == "types" {
        return Err(format!(
            "{}: {domain} is housed in types, which holds nothing domain-specific",
            rules::PLAN
        ));
    }
    let manifest = format!("{CLEAN}/{krate}/Cargo.toml");
    let listed = output(host_git(repo).args(["ls-tree", "--name-only", sha, "--", &manifest]))?;
    if listed.trim().is_empty() {
        return Err(format!(
            "{domain}'s area crate {CLEAN}/{krate} is not in {sha}: a round adds no crate, and \
             a new crate needs a design Jim approves"
        ));
    }
    Ok(krate)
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
        let area = area_of(&repo, &sha, self.domain)?;
        let reviewed = reviewed_crates(&brief_text);
        if self.role == Role::Reviewer && reviewed.is_empty() {
            return Err(format!(
                "a review brief lists the files the round changed, and this one names none \
                 under {CLEAN}"
            ));
        }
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
        Self::workspace(&repo, &sha, &lane.export)?;
        if self.role == Role::Reviewer {
            leave_out_spec_readers(&lane.export, &reviewed)?;
        } else {
            fs::write(
                lane.export.join("CLEANROOM.md"),
                cleanroom_md(self.domain, &area),
            )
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
        let roots = entries(self.role);
        let files = carried_files(&output(
            host_git(repo)
                .args(["ls-tree", "-r", "-z", "--name-only", sha, "--"])
                .args(&roots),
        )?);
        for root in &roots {
            let inside = format!("{root}/");
            if !files.iter().any(|f| f == root || f.starts_with(&inside)) {
                return Err(format!("{root} is not in {sha}"));
            }
        }
        let archive = host_git(repo)
            .args(["archive", "--format=tar", sha, "--"])
            .args(&files)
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

    fn workspace(repo: &Path, sha: &str, dest: &Path) -> Result<(), String> {
        manifest(repo, sha, &clean_crates(dest)?, dest)?;
        write(dest, ".gitignore", "/target\n/vendor\n")?;
        vendor(repo, sha, dest)
    }
}

pub fn manifest(repo: &Path, sha: &str, members: &[String], dest: &Path) -> Result<(), String> {
    let show = |path: &str| output(host_git(repo).args(["show", &format!("{sha}:{path}")]));
    let root: Root<Workspace> = toml::from_str(&show("Cargo.toml")?).map_err(|e| e.to_string())?;
    let ws = root.workspace;
    let approved = show("tools/cleanroom/allowed_deps.txt")?;
    let mut dependencies = BTreeMap::new();
    for name in approved
        .lines()
        .filter_map(|l| l.split('#').next()?.split_whitespace().next())
    {
        let version = ws
            .dependencies
            .get(name)
            .ok_or_else(|| format!("{name} is approved but not a workspace dependency"))?;
        dependencies.insert(name, version);
    }
    let root = Root {
        workspace: Exported {
            dependencies,
            lints: &ws.lints,
            members: members
                .iter()
                .map(|m| format!("crates/clean/{m}"))
                .collect(),
            package: &ws.package,
            resolver: &ws.resolver,
        },
    };
    write(
        dest,
        "Cargo.toml",
        &toml::to_string(&root).map_err(|e| e.to_string())?,
    )
}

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

pub fn init(export: &Path) -> Result<(), String> {
    output(git(export).args(["init", "-q", "--template=", "-b", "main"]))?;
    for folder in ["info", "hooks"] {
        fs::create_dir_all(export.join(".git").join(folder)).map_err(|e| e.to_string())?;
    }
    output(git(export).args(["config", "gc.auto", "0"]))?;
    output(git(export).args(["config", "maintenance.auto", "false"]))?;
    Ok(())
}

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

fn reviewed_crates(brief: &str) -> BTreeSet<String> {
    let inside = format!("{CLEAN}/");
    brief
        .match_indices(&inside)
        .filter_map(|(at, _)| {
            let rest = brief.get(at.saturating_add(inside.len())..)?;
            let (name, _) = rest.split_once('/')?;
            let plain = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            plain.then(|| name.to_owned())
        })
        .collect()
}

fn leave_out_spec_readers(dest: &Path, reviewed: &BTreeSet<String>) -> Result<(), String> {
    let clean = dest.join("crates/clean");
    for krate in fs::read_dir(&clean).map_err(|e| e.to_string())? {
        let krate = krate.map_err(|e| e.to_string())?.path();
        let under_review = krate
            .file_name()
            .is_some_and(|name| reviewed.contains(&*name.to_string_lossy()));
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
        if under_review && runs_vectors && !kept_runs_vectors {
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

fn cleanroom_md(domain: &str, area: &str) -> String {
    format!(
        "# Clean room: {domain}

This repository is everything you may read: every clean crate, every behaviour spec and every
vector file. Build the {domain} model from `docs/behaviours/{domain}.md` and
`scenarios/vectors/{domain}.toml`; the rules are in `docs/cleanroom/DESIGN.md` and
`.agents/skills/implementer/SKILL.md`. Use nothing you remember about how the original game is
programmed (its code, memory layout, disassemblies or annotated listings); if you recognise
something from such a source, report it.

- Write the model as a module of its area crate, `crates/clean/{area}`, with the domain's own
  State and types in that module. Add no crate.
- Build with the mechanisms the models share, which `docs/cleanroom/MECHANISMS.md` lists with
  their modules in `crates/clean/types` and `crates/clean/render`. Where the spec states rows of
  one, your model passes those rows to it, and your report names what it couldn't say.
- Extend a neighbouring clean crate rather than copy it, and keep its vectors passing. A value
  two crates exchange is the type of the crate that receives it. `crates/clean/types` holds only
  what two area crates read, nothing domain-specific. DESIGN.md's \"One engine, written once\"
  gives these rules in full.
- The crates depend on each other, std and the registry crates their manifests name. A new
  dependency between clean crates goes in a manifest, and your report names it; the import
  brings `Cargo.lock` along, so leave it uncommitted. Ask in your report for a registry crate.
  Cargo works offline here.
- The spec is the catalogue: write no catalogue module. Write the domain's spec test target,
  which holds the spec to its vectors with `vector_file::spec::check`, as DESIGN.md's
  \"Behaviours are named and switchable\" shows.
- Check with `cleanroom test`. It runs the code rules of DESIGN.md on every clean crate, the
  clean-room scan on the files you changed, the shared-mechanism list, `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`, and
  passes only when all of them do. A name hit is a word the original's code uses: reword it in
  the player's terms. It also lists each dependency row the import will add for you.
- Commit only the manifests and the Rust files under `src/` and `tests/` of the crates under
  `crates/clean`, each message ending with the trailer `Role: implementer`. Anything else,
  a new crate among it, is refused on import.
- Report a gap you can't explain, with the vector, the field, the expected and actual values and
  the spec entry you suspect.
"
    )
}

#[cfg(test)]
mod tests;
