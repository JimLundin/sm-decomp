mod spec_headers;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::changes;
use crate::literals::{Token, lex};

const CRATES: [(&str, &str); 4] = [
    ("types", "crates/clean/types/src/lib.rs"),
    ("render", "crates/clean/render/src/lib.rs"),
    ("actors", "crates/clean/actors/src/lib.rs"),
    ("collision", "crates/clean/collision/src/lib.rs"),
];
const AREA_CRATES: [&str; 2] = ["actors", "collision"];
pub const LIST: &str = "docs/cleanroom/MECHANISMS.md";
pub const SHARED: &str = "## Shared mechanisms";
pub const DOMAIN: &str = "## Domain modules";
pub const AREA: &str = "## Area crate modules";

pub fn declared(lib: &str) -> BTreeSet<String> {
    let tokens = lex(lib);
    let mut names = BTreeSet::new();
    let mut depth = 0_usize;
    for (index, (_, token)) in tokens.iter().enumerate() {
        match token {
            Token::Punct('{') => depth = depth.saturating_add(1),
            Token::Punct('}') => depth = depth.saturating_sub(1),
            Token::Word(keyword) if keyword == "mod" && depth == 0 => {
                if let Some((_, Token::Word(name))) = tokens.get(index.saturating_add(1))
                    && name != "tests"
                {
                    names.insert(name.clone());
                }
            }
            Token::Word(_)
            | Token::Number(_)
            | Token::TupleIndex
            | Token::Lifetime
            | Token::Text(_)
            | Token::Punct(_) => {}
        }
    }
    names
}

pub fn qualified(krate: &str, lib: &str) -> BTreeSet<String> {
    declared(lib)
        .into_iter()
        .map(|name| format!("{krate}::{name}"))
        .collect()
}

fn row_module<'a>(line: &str, crates: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let first = line.strip_prefix('|')?.split('|').next()?;
    crates.into_iter().find_map(|krate| {
        let after = first.split(&format!("`{krate}::")).nth(1)?;
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        (!name.is_empty()).then(|| format!("{krate}::{name}"))
    })
}

pub fn listed(list: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (mut shared, mut domain, mut area) = (Vec::new(), Vec::new(), Vec::new());
    let mut section: Option<(&mut Vec<String>, bool)> = None;
    for line in list.lines() {
        if line.starts_with("## ") {
            section = match line.trim_end() {
                SHARED => Some((&mut shared, false)),
                DOMAIN => Some((&mut domain, false)),
                AREA => Some((&mut area, true)),
                _ => None,
            };
        } else if let Some((names, in_area)) = section.as_mut() {
            let name = if *in_area {
                row_module(line, AREA_CRATES)
            } else {
                row_module(line, CRATES.map(|(krate, _)| krate))
            };
            names.extend(name);
        }
    }
    (shared, domain, area)
}

pub fn findings(
    declared: &BTreeSet<String>,
    list: &str,
    at_base: Option<&str>,
    specs: &[(String, String)],
) -> Vec<String> {
    let (shared, domain, area) = listed(list);
    let rows: BTreeSet<&String> = shared.iter().chain(&domain).chain(&area).collect();
    let mut out = Vec::new();
    for name in rows.iter().filter(|name| !declared.contains(**name)) {
        out.push(format!(
            "mechanisms: {LIST} lists `{name}`, which its crate's lib.rs doesn't declare: \
             remove its row"
        ));
    }
    for name in declared.iter().filter(|name| !rows.contains(name)) {
        out.push(format!(
            "mechanisms: `{name}` is a module {LIST} doesn't list: build with the mechanism \
             the list names for its shape, or add a row under \"Shared mechanisms\" with the \
             rows it holds and the specs that state them; a family's or a domain's own module \
             of an area crate takes a row under \"Area crate modules\""
        ));
    }
    if let Some(at_base) = at_base {
        let before: BTreeSet<String> = listed(at_base).1.into_iter().collect();
        for name in domain.iter().filter(|name| !before.contains(*name)) {
            out.push(format!(
                "mechanisms: {LIST} adds `{name}` to the domain modules, which only \
                 shrink: a new module of types is a shared mechanism, or the State belongs in \
                 its domain's own crate"
            ));
        }
    }
    for (path, spec) in specs {
        out.extend(spec_headers::findings(path, spec, &shared));
    }
    out
}

pub fn run(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let base = changes::merge_base(root, base)?;
    let mut declared = BTreeSet::new();
    for (krate, path) in CRATES {
        let lib = fs::read_to_string(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        declared.extend(qualified(krate, &lib));
    }
    let list = fs::read_to_string(root.join(LIST)).map_err(|e| format!("{LIST}: {e}"))?;
    let at_base = changes::file_at(root, &base, LIST)?;
    Ok(findings(
        &declared,
        &list,
        at_base.as_deref(),
        &spec_headers::changed(root, &base)?,
    ))
}

#[cfg(test)]
mod tests;
