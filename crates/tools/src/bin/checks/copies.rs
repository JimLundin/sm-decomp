use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::changes::{self, test_file};

const GAME: &str = "crates/game";
const ORIGINAL: [&str; 2] = ["crates/verify", "crates/import"];

const SHORTEST: usize = 24;

fn normal(line: &str) -> Option<String> {
    let text = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let plain = text.len() < SHORTEST
        || text.starts_with("//")
        || text.starts_with("#[")
        || text.starts_with("#![")
        || text
            .trim_start_matches("pub ")
            .trim_start_matches("pub(crate) ")
            .trim_start_matches("pub(super) ")
            .starts_with("use ")
        || text.chars().all(|c| "{}()[];, ".contains(c));
    (!plain).then_some(text)
}

#[derive(Clone)]
struct Origin {
    path: String,
    line: usize,
    at: Option<String>,
}

fn learn(origins: &mut HashMap<String, Origin>, path: &str, text: &str, at: Option<&str>) {
    for (line, text) in (1_usize..).zip(text.lines()) {
        if let Some(key) = normal(text) {
            origins.entry(key).or_insert_with(|| Origin {
                path: path.to_owned(),
                line,
                at: at.map(str::to_owned),
            });
        }
    }
}

fn forget(origins: &mut HashMap<String, Origin>, path: &str, text: &str) {
    if test_file(path) {
        return;
    }
    for line in text.lines() {
        if let Some(key) = normal(line) {
            origins.remove(&key);
        }
    }
}

fn finding(added: &changes::Added, origin: &Origin) -> String {
    let owner = if origin.path.starts_with("crates/import") {
        "import"
    } else {
        "verify"
    };
    let at = origin
        .at
        .as_ref()
        .map(|commit| format!(" at {}", commit.get(..9).unwrap_or(commit)))
        .unwrap_or_default();
    format!(
        "copy: {}:{}: this is {owner}'s code ({}:{}{at}); production behaviour comes from a clean \
         round through the observer: ask the observer for a spec",
        added.path, added.line, origin.path, origin.line
    )
}

const BLOCK_GAP: usize = 3;

fn findings(added: &[changes::Added], origins: &HashMap<String, Origin>) -> Vec<String> {
    let matched: Vec<_> = added
        .iter()
        .filter(|line| !test_file(&line.path))
        .filter_map(|line| Some((line, origins.get(&normal(&line.text)?)?)))
        .collect();
    matched
        .iter()
        .filter(|(line, _)| {
            matched.iter().any(|(other, _)| {
                other.path == line.path
                    && other.line != line.line
                    && other.line.abs_diff(line.line) <= BLOCK_GAP
            })
        })
        .map(|(line, origin)| finding(line, origin))
        .collect()
}

pub fn run(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let base = changes::merge_base(root, base)?;
    let added = changes::added(root, &base, &[GAME])?;
    if added.is_empty() {
        return Ok(Vec::new());
    }
    let mut origins = HashMap::new();
    for directory in ORIGINAL {
        let mut files = Vec::new();
        crate::crate_rules::rust_files(&root.join(directory), &mut files)?;
        for file in files {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let shown = file
                .strip_prefix(root)
                .unwrap_or(&file)
                .display()
                .to_string();
            learn(&mut origins, &shown, &text, None);
        }
    }
    for (path, text) in changes::files_at(root, &base, &ORIGINAL)? {
        learn(&mut origins, &path, &text, Some(&base));
    }
    for (path, text) in changes::files_at(root, &base, &[GAME])? {
        forget(&mut origins, &path, &text);
    }
    Ok(findings(&added, &origins))
}

#[cfg(test)]
mod tests;
