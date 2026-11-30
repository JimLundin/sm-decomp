//! The shared-mechanism list, `docs/cleanroom/MECHANISMS.md`, against the clean types. The
//! implementer's export carries the list, so an implementer builds with the mechanisms the
//! models already share. This check holds the list to the code: it names every module that
//! `crates/clean/types` declares, as a shared mechanism or as a domain module, and every module
//! it names exists. The domain modules only shrink: a new module of `types` is a shared
//! mechanism, listed with the rows it holds and the specs that state them. Changed behaviour
//! specs declare which shared mechanisms supply the form of their rows.

mod spec_headers;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::changes;
use crate::literals::{Token, lex};

const TYPES: &str = "crates/clean/types/src/lib.rs";
pub const LIST: &str = "docs/cleanroom/MECHANISMS.md";
pub const SHARED: &str = "## Shared mechanisms";
pub const DOMAIN: &str = "## Domain modules";

/// The modules the types crate's root declares at its top level, test modules left out.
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
            | Token::Punct(_) => {}
        }
    }
    names
}

/// The module a table row names in its first cell, as `` `types::NAME` ``.
fn row_module(line: &str) -> Option<String> {
    let first = line.strip_prefix('|')?.split('|').next()?;
    let after = first.split("`types::").nth(1)?;
    let name: String = after
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// The modules the list names under its shared mechanisms and under its domain modules.
pub fn listed(list: &str) -> (Vec<String>, Vec<String>) {
    let (mut shared, mut domain) = (Vec::new(), Vec::new());
    let mut section: Option<&mut Vec<String>> = None;
    for line in list.lines() {
        if line.starts_with("## ") {
            section = match line.trim_end() {
                SHARED => Some(&mut shared),
                DOMAIN => Some(&mut domain),
                _ => None,
            };
        } else if let (Some(names), Some(name)) = (section.as_deref_mut(), row_module(line)) {
            names.push(name);
        }
    }
    (shared, domain)
}

pub fn findings(
    declared: &BTreeSet<String>,
    list: Option<&str>,
    at_base: Option<&str>,
    specs: &[(String, String)],
) -> Vec<String> {
    let Some(list) = list else {
        return vec![format!(
            "mechanisms: {LIST} is missing; the implementer's export carries it, so write it \
             with a row for each module of {TYPES}"
        )];
    };
    let (shared, domain) = listed(list);
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for name in shared.iter().chain(&domain) {
        if !seen.insert(name) {
            out.push(format!(
                "mechanisms: {LIST} lists `types::{name}` twice: keep one row"
            ));
        }
        if !declared.contains(name) {
            out.push(format!(
                "mechanisms: {LIST} lists `types::{name}`, which {TYPES} doesn't declare: \
                 remove its row"
            ));
        }
    }
    for name in declared.iter().filter(|name| !seen.contains(name)) {
        out.push(format!(
            "mechanisms: {TYPES} declares `mod {name}`, which {LIST} doesn't list: build with \
             the mechanism the list names for its shape, or add a row under \"Shared \
             mechanisms\" with the rows it holds and the specs that state them"
        ));
    }
    if let Some(at_base) = at_base {
        let before: BTreeSet<String> = listed(at_base).1.into_iter().collect();
        for name in domain.iter().filter(|name| !before.contains(*name)) {
            out.push(format!(
                "mechanisms: {LIST} adds `types::{name}` to the domain modules, which only \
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
    let lib = fs::read_to_string(root.join(TYPES)).map_err(|e| format!("{TYPES}: {e}"))?;
    let list = fs::read_to_string(root.join(LIST)).ok();
    let at_base = changes::file_at(root, &base, LIST)?;
    Ok(findings(
        &declared(&lib),
        list.as_deref(),
        at_base.as_deref(),
        &spec_headers::changed(root, &base)?,
    ))
}

#[cfg(test)]
mod tests;
