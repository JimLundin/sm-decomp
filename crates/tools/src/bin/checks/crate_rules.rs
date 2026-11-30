use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

mod addresses;
mod inventory;
mod shared_art;

const ENGINE: [&str; 3] = ["data", "game", "app"];
const ADDRESSED: [&str; 3] = ["game", "runtime", "app"];
const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

struct Rule {
    name: &'static str,
    crates: &'static [&'static str],
    patterns: &'static [&'static str],
    word_start: bool,
    word_end: bool,
}

const RULES: [Rule; 4] = [
    Rule {
        name: "rule 4 (no probe or observer)",
        crates: &ENGINE,
        patterns: &["[Pp]robes?", "[Oo]bservers?"],
        word_start: false,
        word_end: true,
    },
    Rule {
        name: "rule 5 (no SNES address literal)",
        crates: &ADDRESSED,
        patterns: &[
            "0x7[EeFf]_?%%%%",
            "$%%:?%%%%",
            "0x[89ABCDabcd]%_?[89ABCDEFabcdef]%%%",
            "0x21%%",
            "0x42%%",
            "0x43[01234567]%",
        ],
        word_start: false,
        word_end: true,
    },
    Rule {
        name: "K8 (no expect)",
        crates: &ENGINE,
        patterns: &["#!?\\[ expect ("],
        word_start: false,
        word_end: false,
    },
    Rule {
        name: "K9 (no routine-label names)",
        crates: &ENGINE,
        patterns: &["func_%%_?%%%%", "sub_%%_?%%%%", "loc_%%_?%%%%"],
        word_start: true,
        word_end: true,
    },
];

const fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

fn at(text: &[u8], position: usize, pattern: &[u8]) -> Option<usize> {
    let Some((&first, rest)) = pattern.split_first() else {
        return Some(position);
    };
    let next = text.get(position).copied();
    match first {
        b'%' => next
            .filter(u8::is_ascii_hexdigit)
            .and_then(|_| at(text, position.checked_add(1)?, rest)),
        b' ' => {
            let spaces = text
                .get(position..)?
                .iter()
                .take_while(|byte| byte.is_ascii_whitespace())
                .count();
            at(text, position.checked_add(spaces)?, rest)
        }
        b'[' => {
            let close = rest.iter().position(|&byte| byte == b']')?;
            let (set, after) = rest.split_at(close);
            next.filter(|byte| set.contains(byte))
                .and_then(|_| at(text, position.checked_add(1)?, after.get(1..)?))
        }
        b'\\' => {
            let (&literal, after) = rest.split_first()?;
            (next == Some(literal)).then_some(())?;
            at(text, position.checked_add(1)?, after)
        }
        literal => {
            if let Some((b'?', after)) = rest.split_first() {
                let with = (next == Some(literal))
                    .then(|| at(text, position.checked_add(1)?, after))
                    .flatten();
                return with.or_else(|| at(text, position, after));
            }
            (next == Some(literal)).then_some(())?;
            at(text, position.checked_add(1)?, rest)
        }
    }
}

fn matches(rule: &Rule, line: &str) -> bool {
    let text = line.as_bytes();
    (0..text.len()).any(|start| {
        let starts_word = start == 0 || text.get(start.wrapping_sub(1)).is_some_and(|&b| !word(b));
        if rule.word_start && !starts_word {
            return false;
        }
        rule.patterns.iter().any(|pattern| {
            at(text, start, pattern.as_bytes())
                .is_some_and(|end| !rule.word_end || text.get(end).is_none_or(|&b| !word(b)))
        })
    })
}

pub fn rust_files(directory: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    let mut paths = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{}: {e}", directory.display()))?;
    paths.sort();
    for path in paths {
        if path.is_dir() {
            rust_files(&path, out)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

fn commented(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

fn scan(root: &Path, findings: &mut Vec<String>) -> Result<(), String> {
    for rule in &RULES {
        for krate in rule.crates {
            let directory = root.join("crates").join(krate);
            if !directory.is_dir() {
                continue;
            }
            let mut files = Vec::new();
            rust_files(&directory, &mut files)?;
            for file in files {
                let text =
                    fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                let shown = file
                    .strip_prefix(root)
                    .unwrap_or(&file)
                    .display()
                    .to_string();
                for (number, line) in (1_usize..).zip(text.lines()) {
                    if !commented(line) && matches(rule, line) {
                        findings.push(format!("{}: {shown}:{number}:{line}", rule.name));
                    }
                }
            }
        }
    }
    Ok(())
}

fn has_doc_address(line: &str) -> bool {
    let text = line.as_bytes();
    let hex = |position: usize| text.get(position).is_some_and(u8::is_ascii_hexdigit);
    let ends = |position: usize| !hex(position);
    text.iter().enumerate().any(|(index, &byte)| {
        let after = index.saturating_add(1);
        let address = byte == b'$'
            && ((hex(after)
                && hex(after.saturating_add(1))
                && text.get(after.saturating_add(2)) == Some(&b':')
                && (3..7).all(|offset| hex(after.saturating_add(offset))))
                || ((0..4).all(|offset| hex(after.saturating_add(offset)))
                    && ends(after.saturating_add(4))));
        let bank = |prefix: &[u8]| {
            text.get(index..)
                .is_some_and(|rest| rest.starts_with(prefix))
                && {
                    let mut position = index.saturating_add(prefix.len());
                    if text.get(position) == Some(&b'`') {
                        position = position.saturating_add(1);
                    }
                    text.get(position) == Some(&b'$')
                        && hex(position.saturating_add(1))
                        && hex(position.saturating_add(2))
                        && ends(position.saturating_add(3))
                }
        };
        address || bank(b"bank ") || bank(b"Bank ")
    })
}

fn doc_line(line: &str) -> bool {
    let trimmed = line.trim_start_matches([' ', '\t']);
    (trimmed.starts_with("///") || trimmed.starts_with("//!")) && !trimmed.starts_with("////")
}

fn public(next: &str) -> bool {
    let trimmed = next.trim_start_matches([' ', '\t']);
    if trimmed.starts_with("pub ") || trimmed.starts_with("pub(") {
        return true;
    }
    let mut chars = trimmed.chars();
    if !chars.next().is_some_and(|first| first.is_ascii_uppercase()) {
        return false;
    }
    let after = chars
        .as_str()
        .trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
    let after = after.trim_start_matches([' ', '\t']);
    after.is_empty() || after.starts_with(['(', '{', ',', '='])
}

struct DocRun {
    lines: usize,
    inner: bool,
    first: Option<(usize, String)>,
}

fn doc_addresses(file: &str, text: &str, findings: &mut Vec<String>) {
    let mut run = DocRun {
        lines: 0,
        inner: false,
        first: None,
    };
    let mut flush = |run: &mut DocRun, next: &str| {
        if run.lines > 0
            && let Some((number, line)) = run.first.take()
            && (run.inner || public(next))
        {
            findings.push(format!(
                "rule 6 (no address in a public doc): {file}:{number}: {line}"
            ));
        }
        run.lines = 0;
        run.first = None;
    };
    for (number, line) in (1_usize..).zip(text.lines()) {
        if doc_line(line) {
            if run.lines == 0 {
                run.inner = line.trim_start_matches([' ', '\t']).starts_with("//!");
            }
            run.lines = run.lines.saturating_add(1);
            if run.first.is_none() && has_doc_address(line) {
                run.first = Some((number, line.to_owned()));
            }
        } else if run.lines > 0 && !line.trim_start_matches([' ', '\t']).starts_with("#[") {
            flush(&mut run, line);
        }
    }
    flush(&mut run, "");
}

#[derive(Deserialize)]
struct Deny {
    bans: Bans,
}

#[derive(Deserialize)]
struct Bans {
    build: Build,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Build {
    allow_build_scripts: Vec<String>,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
    resolve: Resolve,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    source: Option<String>,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    kind: Vec<String>,
}

#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    dependencies: Vec<String>,
}

fn toml_file<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The crate an `allow-build-scripts` entry names: cargo-deny takes `name`, `name@version` and
/// `name:requirement`.
fn allowed_name(entry: &str) -> &str {
    entry.split(['@', ':']).next().unwrap_or(entry)
}

/// Every package with a build script whose source is not crates.io, from `cargo metadata` output.
/// cargo-deny's exceptions match names and versions, which a path or git copy can share, so one
/// deny.toml allows is refused too.
fn build_script_findings(metadata: &Metadata, allowed: &[String]) -> Vec<String> {
    let mut findings = Vec::new();
    for package in &metadata.packages {
        let source = package.source.as_deref();
        let build = package
            .targets
            .iter()
            .any(|target| target.kind.iter().any(|kind| kind == "custom-build"));
        if source == Some(CRATES_IO) || !build {
            continue;
        }
        let name = &package.name;
        let version = &package.version;
        let what = if allowed
            .iter()
            .any(|entry| allowed_name(entry) == name.as_str())
        {
            "build script allowed outside crates.io"
        } else {
            "build script outside crates.io"
        };
        findings.push(format!(
            "{what}: {name}@{version} from {}",
            source.unwrap_or("a path")
        ));
    }
    findings
}

fn json_dependency_findings(metadata: &Metadata) -> Vec<String> {
    let mut reaches_json: BTreeSet<_> = metadata
        .packages
        .iter()
        .filter(|package| package.name == "serde_json")
        .map(|package| &package.id)
        .collect();
    // cargo-deny permits tools to wrap serde_json. Hold that boundary across indirect edges too.
    loop {
        let before = reaches_json.len();
        for node in &metadata.resolve.nodes {
            if node.dependencies.iter().any(|id| reaches_json.contains(id)) {
                reaches_json.insert(&node.id);
            }
        }
        if reaches_json.len() == before {
            break;
        }
    }
    metadata
        .packages
        .iter()
        .filter(|package| {
            package.name != "tools"
                && metadata.workspace_members.contains(&package.id)
                && reaches_json.contains(&package.id)
        })
        .map(|package| format!("serde_json is restricted to tooling: {}", package.name))
        .collect()
}

fn cargo_metadata(root: &Path) -> Result<Metadata, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = std::process::Command::new(cargo)
        .args([
            "metadata",
            "--locked",
            "--all-features",
            "--format-version",
            "1",
        ])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    parse_metadata(&output.stdout)
}

fn parse_metadata(bytes: &[u8]) -> Result<Metadata, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("cargo metadata: {e}"))
}

pub fn run(root: &Path) -> Result<Vec<String>, String> {
    let metadata = cargo_metadata(root)?;
    let deny: Deny = toml_file(&root.join("deny.toml"))?;
    let mut findings = build_script_findings(&metadata, &deny.bans.build.allow_build_scripts);
    let readme = root.join("crates/README.md");
    let text = fs::read_to_string(&readme).map_err(|e| format!("{}: {e}", readme.display()))?;
    findings.extend(json_dependency_findings(&metadata));
    findings.extend(inventory::findings(&metadata, &text)?);
    scan(root, &mut findings)?;
    addresses::scan(root, &mut findings)?;
    let mut files = Vec::new();
    rust_files(&root.join("crates/data/src"), &mut files)?;
    for file in files {
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let shown = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        doc_addresses(&shown, &text, &mut findings);
    }
    shared_art::scan(root, &mut findings)?;
    Ok(findings)
}

#[cfg(test)]
mod tests;
