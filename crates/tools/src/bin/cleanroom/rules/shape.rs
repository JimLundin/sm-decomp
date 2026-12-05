use std::collections::BTreeSet;

use super::lex::{Kind, Toks};

pub struct Shape {
    pub file: usize,
    pub tag: &'static str,
    pub detail: String,
}

pub fn module_of(path: &str) -> String {
    let stem = path.strip_suffix(".rs").unwrap_or(path);
    let stem = ["lib", "main", "mod"]
        .iter()
        .find_map(|leaf| {
            stem.strip_suffix(leaf)
                .filter(|rest| rest.is_empty() || rest.ends_with('/'))
        })
        .map_or(stem, |rest| rest.trim_end_matches('/'));
    if stem.is_empty() {
        "crate".to_owned()
    } else {
        format!("crate::{}", stem.replace('/', "::"))
    }
}

fn parent(module: &str) -> String {
    module
        .rsplit_once("::")
        .map_or_else(|| module.to_owned(), |(up, _)| up.to_owned())
}

pub fn check(toks: Toks<'_>, modules: &[String]) -> Vec<Shape> {
    let skip = test_items(toks);
    layering(toks, &skip, modules)
}

fn test_items(toks: Toks<'_>) -> Vec<bool> {
    let mut skip = vec![false; toks.len()];
    let mut a = 0usize;
    while a < toks.len() {
        if toks.cfg_test_at(a) {
            let end = toks.after_item(a.saturating_add(7));
            for slot in skip.iter_mut().take(end).skip(a) {
                *slot = true;
            }
            a = end;
        } else {
            a = a.saturating_add(1);
        }
    }
    skip
}

fn skipped(skip: &[bool], i: usize) -> bool {
    skip.get(i).copied().unwrap_or(false)
}

struct Edge {
    from: String,
    to: String,
    file: usize,
    line: usize,
}

fn references(
    toks: Toks<'_>,
    modules: &BTreeSet<String>,
    at: usize,
    current: &str,
    from: &str,
    edges: &mut Vec<Edge>,
) {
    let start = at;
    let mut k = at;
    let mut cur = current.to_owned();
    while k < toks.len() && toks.is(k, Kind::Word) {
        match toks.text(k) {
            "super" => cur = parent(&cur),
            "crate" => "crate".clone_into(&mut cur),
            "self" => {}
            name => {
                let child = format!("{cur}::{name}");
                if !modules.contains(&child) {
                    break;
                }
                cur = child;
            }
        }
        if toks.text(k.saturating_add(1)) != "::" {
            break;
        }
        k = k.saturating_add(2);
    }
    if toks.text(k) == "{" {
        let end = toks.after_group(k);
        let mut depth = 0usize;
        for j in k.saturating_add(1)..end.saturating_sub(1) {
            if depth == 0 && (j == k.saturating_add(1) || toks.text(j.wrapping_sub(1)) == ",") {
                references(toks, modules, j, &cur, from, edges);
            }
            match toks.kind(j) {
                Some(Kind::Open) => depth = depth.saturating_add(1),
                Some(Kind::Close) => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        return;
    }
    if cur != from && !edges.iter().any(|e| e.from == from && e.to == cur) {
        let token = toks.get(start);
        edges.push(Edge {
            from: from.to_owned(),
            to: cur,
            file: token.map_or(0, |t| t.file),
            line: token.map_or(0, |t| t.line),
        });
    }
}

fn layering(toks: Toks<'_>, skip: &[bool], file_modules: &[String]) -> Vec<Shape> {
    let modules: BTreeSet<String> = file_modules.iter().cloned().collect();
    let mut edges = Vec::new();
    for a in 0..toks.len() {
        let word = toks.text(a);
        if skipped(skip, a)
            || !toks.is(a, Kind::Word)
            || toks.text(a.saturating_add(1)) != "::"
            || matches!(toks.text(a.wrapping_sub(1)), "::" | ".")
        {
            continue;
        }
        let Some(from) = toks.get(a).and_then(|t| file_modules.get(t.file)) else {
            continue;
        };
        if matches!(word, "crate" | "super" | "self")
            || modules.contains(&format!("{from}::{word}"))
        {
            references(toks, &modules, a, from, from, &mut edges);
        }
    }
    let reaches = |from: &str, to: &str| {
        let mut seen = BTreeSet::from([from.to_owned()]);
        let mut frontier = vec![from.to_owned()];
        while let Some(m) = frontier.pop() {
            for e in edges.iter().filter(|e| e.from == m) {
                if e.to == to {
                    return true;
                }
                if seen.insert(e.to.clone()) {
                    frontier.push(e.to.clone());
                }
            }
        }
        false
    };
    edges
        .iter()
        .filter(|e| reaches(&e.to, &e.from))
        .map(|e| Shape {
            file: e.file,
            tag: "layering",
            detail: format!(
                "line {}: {} names {}, and {} reaches {}: modules import in one direction only",
                e.line, e.from, e.to, e.to, e.from
            ),
        })
        .collect()
}

#[cfg(test)]
mod tests;
