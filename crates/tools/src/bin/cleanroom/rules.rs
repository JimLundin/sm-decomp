mod lex;
mod manifest;
mod shape;
mod source;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use manifest::{Approval, Checked, WorkspaceFile, normal};
use source::{Include, VectorRead};

pub const VECTOR_FILE: &str = "crates/vector_file";
pub const PLAN: &str = "docs/architecture/domains.toml";
pub const DENY: &str = "deny.toml";
const CLEAN: &str = "crates/clean";

#[derive(Deserialize)]
struct Model {
    name: String,
    #[serde(rename = "crate")]
    krate: Option<String>,
}

#[derive(Deserialize)]
struct Plan {
    #[serde(default)]
    model: Vec<Model>,
}

impl Model {
    fn area(&self) -> String {
        self.krate
            .clone()
            .unwrap_or_else(|| self.name.replace('-', "_"))
    }
}

fn plan(text: &str) -> Result<Plan, String> {
    toml::from_str(text).map_err(|e| format!("{PLAN}: {e}"))
}

fn housed(text: &str) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut crates: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for model in plan(text)?.model {
        crates.entry(model.area()).or_default().push(model.name);
    }
    Ok(crates)
}

pub fn area_crate(text: &str, domain: &str) -> Result<String, String> {
    plan(text)?
        .model
        .iter()
        .find(|model| model.name == domain)
        .map(Model::area)
        .ok_or_else(|| {
            format!(
                "{domain} has no [[model]] entry in {PLAN}: a new domain is a [[model]] entry \
                 naming the existing area crate that holds it, added before the export"
            )
        })
}

#[derive(Deserialize)]
struct DenyFile {
    bans: Bans,
}

#[derive(Deserialize)]
struct Bans {
    #[serde(default)]
    deny: Vec<DenyRow>,
}

#[derive(Deserialize)]
struct DenyRow {
    #[serde(rename = "crate")]
    krate: String,
    #[serde(default)]
    wrappers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    pub dependent: String,
    pub target: String,
}

impl fmt::Display for Edge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{DENY}: the \"{}\" row's wrappers lack \"{}\", which depends on it",
            self.target, self.dependent
        )
    }
}

fn clean_target(krate: &str, path: &str) -> Option<String> {
    let target = normal(&Path::new(CLEAN).join(krate).join(path))?;
    let name = target.file_name()?.to_str()?.to_owned();
    let clean = target.parent() == Some(Path::new(CLEAN)) && name != krate;
    (clean || target == Path::new(VECTOR_FILE)).then_some(name)
}

pub fn dependencies(root: &Path) -> Result<BTreeSet<Edge>, String> {
    let clean = root.join(CLEAN);
    let mut edges = BTreeSet::new();
    for entry in fs::read_dir(&clean).map_err(|e| format!("{}: {e}", clean.display()))? {
        let dir = entry.map_err(|e| e.to_string())?.path();
        let Some(krate) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !dir.join("Cargo.toml").is_file() {
            continue;
        }
        let paths = manifest::path_dependencies(&read(&dir.join("Cargo.toml"))?)
            .map_err(|e| format!("{}: {e}", dir.join("Cargo.toml").display()))?;
        for path in paths {
            if let Some(target) = clean_target(krate, &path) {
                edges.insert(Edge {
                    dependent: krate.to_owned(),
                    target,
                });
            }
        }
    }
    Ok(edges)
}

pub fn missing_rows(deny: &str, edges: &BTreeSet<Edge>) -> Result<Vec<Edge>, String> {
    let rows = toml::from_str::<DenyFile>(deny)
        .map_err(|e| format!("{DENY}: {e}"))?
        .bans
        .deny;
    let mut missing = Vec::new();
    for edge in edges {
        let row = rows
            .iter()
            .find(|row| row.krate == edge.target)
            .ok_or_else(|| format!("{DENY} has no row for {}", edge.target))?;
        if !row.wrappers.contains(&edge.dependent) {
            missing.push(edge.clone());
        }
    }
    Ok(missing)
}

pub struct Finding {
    pub path: String,
    pub tag: &'static str,
    pub detail: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: {}", self.path, self.tag, self.detail)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Level {
    Plain(String),
    Table { level: String },
}

#[derive(Deserialize, Default)]
struct LintTables {
    #[serde(default)]
    rust: BTreeMap<String, Level>,
    #[serde(default)]
    clippy: BTreeMap<String, Level>,
}

#[derive(Deserialize)]
struct TrustedWorkspace {
    #[serde(default)]
    lints: LintTables,
}

#[derive(Deserialize)]
struct Trusted {
    workspace: TrustedWorkspace,
}

pub struct Policy {
    denied: BTreeSet<String>,
    approved: BTreeMap<String, Approval>,
    housed: BTreeMap<String, Vec<String>>,
}

impl Policy {
    pub fn load(trusted: &Path) -> Result<Self, String> {
        let manifest = read(&trusted.join("Cargo.toml"))?;
        let lints = toml::from_str::<Trusted>(&manifest)
            .map_err(|e| format!("{}: {e}", trusted.join("Cargo.toml").display()))?
            .workspace
            .lints;
        let pinned = toml::from_str::<WorkspaceFile>(&manifest)
            .map_err(|e| e.to_string())?
            .workspace
            .dependencies;
        let mut denied = BTreeSet::from(["warnings".to_owned()]);
        for (prefix, table) in [("", &lints.rust), ("clippy::", &lints.clippy)] {
            for (name, level) in table {
                let level = match level {
                    Level::Plain(level) | Level::Table { level } => level,
                };
                if matches!(level.as_str(), "deny" | "forbid") {
                    denied.insert(format!("{prefix}{name}"));
                }
            }
        }
        let mut approved = BTreeMap::new();
        for line in read(&trusted.join("tools/cleanroom/allowed_deps.txt"))?.lines() {
            let fields: Vec<&str> = line
                .split('#')
                .next()
                .unwrap_or_default()
                .split_whitespace()
                .collect();
            let [name, kinds, features] = fields.as_slice() else {
                if fields.is_empty() {
                    continue;
                }
                return Err(format!("allowed_deps.txt: `{line}` is not three columns"));
            };
            let version = pinned
                .get(*name)
                .and_then(manifest::Dep::version)
                .filter(|v| v.starts_with('='))
                .ok_or_else(|| format!("{name} needs an exact workspace version"))?;
            approved.insert(
                (*name).to_owned(),
                Approval {
                    version,
                    kinds: kinds.split(',').map(str::to_owned).collect(),
                    features: features
                        .split(',')
                        .filter(|f| *f != "-")
                        .map(str::to_owned)
                        .collect(),
                },
            );
        }
        let plan = trusted.join(PLAN);
        let housed = if plan.is_file() {
            housed(&read(&plan)?)?
        } else {
            BTreeMap::new()
        };
        Ok(Self {
            denied,
            approved,
            housed,
        })
    }

    fn domains(&self, krate: &str) -> Vec<String> {
        if krate == "types" {
            return Vec::new();
        }
        self.housed
            .get(krate)
            .cloned()
            .unwrap_or_else(|| vec![krate.replace('_', "-")])
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, bool)>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        let kind = entry
            .file_type()
            .map_err(|e| format!("{}: {e}", entry.path().display()))?;
        if kind.is_dir() {
            walk(&entry.path(), &path, out)?;
        } else {
            out.push((path, kind.is_symlink()));
        }
    }
    Ok(())
}

fn is_test_file(path: &str) -> bool {
    path.starts_with("tests/") || path.contains("/tests/") || path.ends_with("/tests.rs")
}

fn include_allowed(target: &Path, text: bool, domains: &[String]) -> bool {
    let Some(target) = target.to_str() else {
        return false;
    };
    if text
        && domains
            .iter()
            .any(|domain| target == format!("docs/behaviours/{domain}.md"))
    {
        return true;
    }
    text && Path::new(target).extension().is_some_and(|e| e == "rs")
        && target
            .strip_prefix("crates/clean/")
            .is_some_and(|rest| rest.contains("/src/"))
}

fn out_of_domain_reads(
    file: &str,
    reads: Vec<VectorRead>,
    domains: &[String],
    push: &mut impl FnMut(String, &'static str, String),
) {
    for read in reads {
        if !read.as_ref().is_some_and(|named| domains.contains(named)) {
            let call = read.map_or_else(|| "vector_file".to_owned(), |d| format!("\"{d}\""));
            let own = domains.join("\" or \"");
            let detail = format!("{call} is not vector_file::read(\"{own}\")");
            push(file.to_owned(), "vector-read", detail);
        }
    }
}

pub fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut files = Vec::new();
    walk(dir, "", &mut files)?;
    out.extend(
        files
            .into_iter()
            .filter(|(p, link)| !link && Path::new(p).extension().is_some_and(|e| e == "rs"))
            .map(|(p, _)| dir.join(p)),
    );
    Ok(())
}

pub fn reads_docs(text: &str) -> bool {
    let toks = lex::tokens(text, 0);
    let toks = lex::Toks(&toks);
    (0..toks.len()).any(|i| {
        matches!(toks.text(i), "include" | "include_str" | "include_bytes")
            && toks.punct(i.saturating_add(1), "!")
            && toks.is(i.saturating_add(2), lex::Kind::Open)
            && toks
                .get(i.saturating_add(3))
                .is_some_and(|t| t.kind == lex::Kind::Lit && t.text.contains("docs/"))
    })
}

pub fn reads_vectors(text: &str) -> bool {
    let toks = lex::tokens(text, 0);
    let toks = lex::Toks(&toks);
    (0..toks.len()).any(|i| {
        toks.is(i, lex::Kind::Word)
            && toks.text(i) == "vector_file"
            && toks.punct(i.saturating_add(1), "::")
            && toks.text(i.saturating_add(2)) == "read"
    })
}

pub fn file_modules(text: &str) -> Vec<String> {
    let toks = lex::tokens(text, 0);
    let toks = lex::Toks(&toks);
    (0..toks.len())
        .filter(|&i| {
            toks.is(i, lex::Kind::Word)
                && toks.text(i) == "mod"
                && toks.is(i.saturating_add(1), lex::Kind::Word)
                && toks.punct(i.saturating_add(2), ";")
        })
        .map(|i| toks.text(i.saturating_add(1)).to_owned())
        .collect()
}

pub fn check(root: &Path, policy: &Policy) -> Result<Vec<Finding>, String> {
    let clean = root.join("crates/clean");
    let mut out = Vec::new();
    if !clean.is_dir() {
        return Ok(out);
    }
    let mut crates: Vec<_> = fs::read_dir(&clean)
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| format!("{}: {e}", clean.display()))?;
    crates.sort_by_key(fs::DirEntry::file_name);
    let workspace = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    for entry in crates {
        if entry.path().is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            check_crate(root, &name, &workspace, policy, &mut out)?;
        }
    }
    Ok(out)
}

fn check_crate(
    root: &Path,
    name: &str,
    workspace: &str,
    policy: &Policy,
    out: &mut Vec<Finding>,
) -> Result<(), String> {
    let rel = format!("crates/clean/{name}");
    let dir = root.join(&rel);
    let domains = policy.domains(name);
    let mut push = |path: String, tag: &'static str, detail: String| {
        out.push(Finding { path, tag, detail });
    };
    let mut files = Vec::new();
    walk(&dir, "", &mut files)?;
    if files.iter().any(|(p, link)| p == "Cargo.toml" && !link) {
        let checked = Checked {
            crate_dir: Path::new(&rel),
            root: Path::new(""),
            approved: &policy.approved,
        };
        let manifest = read(&dir.join("Cargo.toml"))?;
        for (tag, detail) in checked.check(&manifest, workspace) {
            push(format!("{rel}/Cargo.toml"), tag, detail);
        }
        for path in manifest::path_dependencies(&manifest).unwrap_or_default() {
            if clean_target(name, &path).is_none() {
                push(
                    format!("{rel}/Cargo.toml"),
                    "dep-path",
                    format!("\"{path}\" is not another clean crate or {VECTOR_FILE}"),
                );
            }
        }
    }
    let mut library: Vec<(String, String)> = Vec::new();
    for (path, link) in &files {
        let source = (path.starts_with("src/") || path.starts_with("tests/"))
            && Path::new(path).extension().is_some_and(|e| e == "rs");
        if *link || !source {
            continue;
        }
        let text = read(&dir.join(path))?;
        let toks = lex::tokens(&text, 0);
        let found = source::check(lex::Toks(&toks), is_test_file(path), &policy.denied);
        let file = format!("{rel}/{path}");
        for hit in found.hits {
            push(file.clone(), hit.tag, hit.detail);
        }
        for include in found.includes {
            match include {
                Include::Literal { path: lit, text } => {
                    let parent = Path::new(&file).parent().unwrap_or_else(|| Path::new(""));
                    let allowed = normal(&parent.join(&lit))
                        .is_some_and(|target| include_allowed(&target, text, &domains));
                    if !allowed {
                        push(
                            file.clone(),
                            "include-path",
                            format!(
                                "\"{lit}\" is not \"{}\"'s spec or a clean crate's source",
                                domains.join("\" or \"")
                            ),
                        );
                    }
                }
                Include::Other(call) => {
                    push(
                        file.clone(),
                        "include-path",
                        format!("{call} is not a literal path"),
                    );
                }
            }
        }
        out_of_domain_reads(&file, found.vector_reads, &domains, &mut push);
        if let Some(lib) = path
            .strip_prefix("src/")
            .filter(|p| !is_test_file(&format!("/{p}")))
        {
            library.push((lib.to_owned(), text));
        }
    }
    let modules: Vec<String> = library.iter().map(|(p, _)| shape::module_of(p)).collect();
    let toks: Vec<lex::Token> = library
        .iter()
        .enumerate()
        .flat_map(|(i, (_, text))| lex::tokens(text, i))
        .collect();
    for found in shape::check(lex::Toks(&toks), &modules) {
        let path = library.get(found.file).map_or("", |(p, _)| p.as_str());
        push(format!("{rel}/src/{path}"), found.tag, found.detail);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
