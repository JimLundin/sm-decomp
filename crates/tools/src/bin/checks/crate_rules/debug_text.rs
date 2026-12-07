use std::fs;
use std::path::{Path, PathBuf};

use crate::changes::test_file;
use crate::literals::{Literal, Token, lex, lex_strings, outside_tests};

const REPLAY_FILE: &str = "crates/verify/src/replay.rs";
const REPLAY_DIRECTORY: &str = "crates/verify/src/replay";
/// The one item replay may format with Debug: an unforeseen fault's text, for people.
const FAILURE_TEXT: &str = "fn failure_text";

/// Whether a format string holds a Debug placeholder such as `{x:?}` or `{:#?}`.
fn debug_placeholder(text: &str) -> bool {
    let mut rest = text;
    while let Some((_, after)) = rest.split_once('{') {
        if let Some(escaped) = after.strip_prefix('{') {
            rest = escaped;
            continue;
        }
        let Some((placeholder, next)) = after.split_once('}') else {
            return false;
        };
        if placeholder
            .rsplit_once(':')
            .is_some_and(|(_, format)| format.ends_with('?'))
        {
            return true;
        }
        rest = next;
    }
    false
}

/// Debug placeholders outside test code and outside `failure_text`.
fn findings(text: &str) -> Vec<Literal> {
    outside_tests(&lex_strings(text), |token| match token {
        Token::Text(text) if debug_placeholder(text) => Some(text.clone()),
        Token::Word(_)
        | Token::Number(_)
        | Token::TupleIndex
        | Token::Lifetime
        | Token::Punct(_)
        | Token::Text(_) => None,
    })
    .into_iter()
    .filter(|found| found.item != FAILURE_TEXT)
    .collect()
}

/// The modules `file` declares under `#[cfg(test)]`, as paths without an extension.
fn test_modules(file: &Path, text: &str) -> Vec<PathBuf> {
    let directory = file.with_extension("");
    lex(text)
        .windows(10)
        .filter_map(|window| match window {
            [
                (_, Token::Punct('#')),
                (_, Token::Punct('[')),
                (_, Token::Word(cfg)),
                (_, Token::Punct('(')),
                (_, Token::Word(condition)),
                (_, Token::Punct(')')),
                (_, Token::Punct(']')),
                (_, Token::Word(keyword)),
                (_, Token::Word(name)),
                (_, Token::Punct(';')),
            ] if cfg == "cfg" && condition == "test" && keyword == "mod" => {
                Some(directory.join(name))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn scan(root: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let mut files = vec![root.join(REPLAY_FILE)];
    super::rust_files(&root.join(REPLAY_DIRECTORY), &mut files)?;
    let mut texts = Vec::new();
    let mut tested = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        tested.extend(test_modules(&file, &text));
        texts.push((file, text));
    }
    for (file, text) in texts {
        let shown = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        let module = file.with_extension("");
        if test_file(&shown) || tested.iter().any(|test| module.starts_with(test)) {
            continue;
        }
        for found in findings(&text) {
            out.push(format!(
                "replay Debug text: {shown}:{}: `{}` in `{}` formats with Debug; observe a \
                 value with `Observation::encoded` or an explicit name, and name an unforeseen \
                 fault with `failure_text`",
                found.line, found.spelling, found.item
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
