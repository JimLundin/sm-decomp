use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

mod addresses;
mod debug_text;
mod inventory;
mod shared_art;

const ENGINE: [&str; 3] = ["data", "game", "app"];
const ADDRESSED: [&str; 3] = ["game", "runtime", "app"];

struct Rule {
    name: &'static str,
    crates: &'static [&'static str],
    patterns: &'static [&'static str],
    word_start: bool,
    word_end: bool,
}

const RULES: [Rule; 5] = [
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
    Rule {
        name: "I7 (no ROM reader in game)",
        crates: &["game"],
        patterns: &["data::rom", "import::"],
        word_start: true,
        word_end: false,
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
    let readme = root.join("crates/README.md");
    let text = fs::read_to_string(&readme).map_err(|e| format!("{}: {e}", readme.display()))?;
    let mut findings = inventory::findings(&metadata, &text)?;
    scan(root, &mut findings)?;
    addresses::scan(root, &mut findings)?;
    debug_text::scan(root, &mut findings)?;
    shared_art::scan(root, &mut findings)?;
    Ok(findings)
}

#[cfg(test)]
mod tests;
