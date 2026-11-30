use std::fs;
use std::path::Path;

use super::LIST;
use crate::changes;

const SPECS: &str = "docs/behaviours/";
const LABEL: &str = "Mechanisms:";

fn is_spec(path: &str) -> bool {
    path.strip_prefix(SPECS)
        .and_then(|name| name.strip_suffix(".md"))
        .is_some_and(|name| !name.is_empty() && !name.contains(['.', '/']))
}

pub fn changed(root: &Path, base: &str) -> Result<Vec<(String, String)>, String> {
    changes::changed_paths(root, base, SPECS)?
        .into_iter()
        .filter(|path| is_spec(path))
        .map(|path| {
            let text = fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
            Ok((path, text))
        })
        .collect()
}

fn fence_marker(line: &str) -> Option<(u8, usize)> {
    let marker = *line.as_bytes().first()?;
    let width = line.bytes().take_while(|byte| *byte == marker).count();
    (matches!(marker, b'`' | b'~') && width >= 3).then_some((marker, width))
}

fn declarations(spec: &str) -> impl Iterator<Item = &str> {
    let mut fence = None;
    spec.lines()
        .filter(move |line| {
            let trimmed = line.trim();
            let marker = fence_marker(trimmed);
            match (fence, marker) {
                (None, Some(marker)) => fence = Some(marker),
                (Some((open, width)), Some((mark, run)))
                    if open == mark && run >= width && run == trimmed.len() =>
                {
                    fence = None;
                }
                _ => return fence.is_none(),
            }
            false
        })
        .take_while(|line| !line.starts_with("##") || line.trim_end() == "## Header")
        .filter_map(|line| line.strip_prefix(LABEL).map(str::trim))
}

pub fn findings(path: &str, spec: &str, shared: &[String]) -> Vec<String> {
    let mut declarations = declarations(spec);
    let Some(value) = declarations.next() else {
        return vec![format!(
            "mechanisms: {path}: add a `{LABEL}` line to the header with the shared mechanisms \
             from {LIST}, or write `{LABEL} none`"
        )];
    };
    if declarations.next().is_some() {
        return vec![format!(
            "mechanisms: {path}: use one `{LABEL}` line with the shared mechanisms from {LIST}"
        )];
    }
    if value == "none" {
        return Vec::new();
    }
    value
        .split(',')
        .map(str::trim)
        .filter(|token| {
            let name = token
                .strip_prefix('`')
                .and_then(|token| token.strip_suffix('`'))
                .unwrap_or(token);
            !name
                .strip_prefix("types::")
                .is_some_and(|name| shared.iter().any(|listed| listed == name))
        })
        .map(|token| {
            format!(
                "mechanisms: {path}: `{LABEL}` item {token:?} must name a shared mechanism \
                 from {LIST}"
            )
        })
        .collect()
}
