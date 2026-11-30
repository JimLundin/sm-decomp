//! The decisions a change adds to `game` outside its platform. Game holds four kinds of code
//! ([PROCESS](../../../../../docs/cleanroom/PROCESS.md#game-holds-the-platform)): the content
//! loader, the loop runner over the clean schedule, the encoders and the outputs. `PLATFORM`
//! names their modules. Every other module of game decides what the player sees, which a clean
//! model owns. So a change fails when it adds a module to game outside the platform, or a
//! decision to a module outside it.
//!
//! A decision is a branch (`if`, `matches!`), a loop (`while`, `for`, `loop`), a match arm (`=>`)
//! or a comparison (`==`, `!=`, `<`, `<=`, `>`, `>=`). The tokens can't tell `<` and `>` from a
//! generic's brackets, so those count only where the line spells them as rustfmt writes a
//! comparison. The check can't tell a rule of the game from a
//! dispatch arm or a conversion between two types, so it counts all of them: dispatch belongs to
//! the loop runner, and a conversion between near-duplicate types is a finding of its own (MODEL
//! §1 decision 38). Test code is left out: `#[cfg(test)]` and `#[test]` items, and the
//! `tests.rs` and `tests/` files.
//!
//! The modules outside the platform today, with their decisions and the behaviour the design
//! review found in them, are the committed baseline. The baseline only shrinks, as clean rounds
//! take each decision out of game.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use serde::Deserialize;

use crate::changes;
use crate::literals::{Token, lex, test_file};

const GAME: &str = "crates/game/src";
pub const BASELINE: &str = "crates/tools/src/bin/checks/game_boundary.toml";
const REWRITE: &str = "`cargo checks game-boundary --write` rewrites the baseline";

/// Game's platform, by module and the kind of code it holds. A name is that file, or a module
/// with its `.rs` file and its folder.
const PLATFORM: [(&str, &str); 12] = [
    ("lib.rs", "the crate's module list"),
    ("content", "the content loader"),
    ("frame", "the loop runner over the clean schedule"),
    ("world", "the world state the loop runner steps"),
    ("exact", "the encoders"),
    ("commit", "the outputs: the frame's commit"),
    ("intent.rs", "the outputs: what a frame draws"),
    ("state/mod.rs", "the outputs' module list"),
    ("state/render.rs", "the outputs: a drawn block's place"),
    ("state/video.rs", "the outputs: the video image"),
    (
        "state/video_flags.rs",
        "the outputs: the video image's layer masks",
    ),
    ("state/sram", "the outputs: the cartridge's memory"),
];

const FIX: &str = "Game holds only its platform: the content loader, the loop runner, the \
                   encoders and the outputs (`PLATFORM` in crates/tools/src/bin/checks/\
                   game_boundary.rs). Put an encoder under exact/ and an output under state/; \
                   report a decision of the game as a finding for a clean round \
                   (.agents/skills/integrator/SKILL.md, step 2)";

/// One module's entry: its decisions, and the behaviour the design review found there.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub decisions: usize,
    #[serde(default)]
    pub leaks: Vec<String>,
}

pub type Baseline = BTreeMap<String, Entry>;

/// Whether `path`, relative to game's `src/`, is in the platform.
pub fn platform(path: &str) -> bool {
    PLATFORM.iter().any(|(module, _)| {
        path == *module || path == format!("{module}.rs") || path.starts_with(&format!("{module}/"))
    })
}

fn word(tokens: &[(usize, Token)], index: usize, expected: &str) -> bool {
    matches!(tokens.get(index), Some((_, Token::Word(word))) if word == expected)
}

fn punct(tokens: &[(usize, Token)], index: usize, expected: char) -> bool {
    matches!(tokens.get(index), Some((_, Token::Punct(c))) if *c == expected)
}

fn test_attribute(tokens: &[(usize, Token)], index: usize) -> bool {
    let at = |offset: usize| index.saturating_add(offset);
    punct(tokens, index, '#')
        && punct(tokens, at(1), '[')
        && (word(tokens, at(2), "test") && punct(tokens, at(3), ']')
            || word(tokens, at(2), "cfg")
                && punct(tokens, at(3), '(')
                && word(tokens, at(4), "test")
                && punct(tokens, at(5), ')'))
}

/// The index after the item that starts at `index`: past its body's closing brace, or its
/// semicolon when it has no body.
fn item_end(tokens: &[(usize, Token)], index: usize) -> usize {
    let mut nest = 0_usize;
    let mut braces = 0_usize;
    for (offset, (_, token)) in tokens.iter().enumerate().skip(index) {
        let Token::Punct(c) = token else { continue };
        match c {
            '(' | '[' => nest = nest.saturating_add(1),
            ')' | ']' => nest = nest.saturating_sub(1),
            '{' => braces = braces.saturating_add(1),
            '}' => {
                braces = braces.saturating_sub(1);
                if braces == 0 {
                    return offset.saturating_add(1);
                }
            }
            ';' if nest == 0 && braces == 0 => return offset.saturating_add(1),
            _ => {}
        }
    }
    tokens.len()
}

/// What an operator starting at `index` spells.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Operator {
    /// `==`, `!=` or `=>`, which the tokens settle.
    Settled,
    /// `<=` or `>=`, which the tokens can't tell from a generic's close before `=`.
    OrEqual,
    /// A lone `<` or `>`, which the tokens can't tell from a generic's bracket.
    Strict,
}

fn operator(tokens: &[(usize, Token)], index: usize) -> Option<Operator> {
    let Some((_, Token::Punct(first))) = tokens.get(index) else {
        return None;
    };
    let follows = |c: char| punct(tokens, index.saturating_add(1), c);
    let after = |c: char| {
        index
            .checked_sub(1)
            .is_some_and(|before| punct(tokens, before, c))
    };
    match first {
        '=' if follows('>') || follows('=') => Some(Operator::Settled),
        '!' if follows('=') => Some(Operator::Settled),
        '<' | '>' if after(*first) || follows(*first) => None,
        '<' | '>' if follows('=') => Some(Operator::OrEqual),
        '>' if after('-') || after('=') => None,
        '<' | '>' => Some(Operator::Strict),
        _ => None,
    }
}

/// The `<=` and `>=` a line of source spells, outside `<<=` and `>>=`.
fn spelt_or_equal(line: &str) -> usize {
    let bytes = line.as_bytes();
    bytes
        .windows(2)
        .enumerate()
        .filter(|(at, pair)| {
            matches!(pair, [b'<' | b'>', b'='])
                && at.checked_sub(1).and_then(|before| bytes.get(before)) != pair.first()
        })
        .count()
}

/// The lone `<` and `>` a line of source spells as rustfmt writes a comparison: a space on each
/// side, or opening a line that continues one.
fn spelt_strict(line: &str) -> usize {
    let spaced = line
        .as_bytes()
        .windows(3)
        .filter(|three| matches!(three, [b' ', b'<' | b'>', b' ']))
        .count();
    let trimmed = line.trim_start();
    let opening =
        trimmed.len() < line.len() && (trimmed.starts_with("< ") || trimmed.starts_with("> "));
    spaced.saturating_add(usize::from(opening))
}

/// The line of each decision outside test code in one file's text.
pub fn decisions(text: &str) -> Vec<usize> {
    let tokens = lex(text);
    let mut lines = Vec::new();
    let mut candidates: BTreeMap<(usize, bool), usize> = BTreeMap::new();
    let mut index = 0_usize;
    let mut impl_header = false;
    while let Some((line, token)) = tokens.get(index) {
        if test_attribute(&tokens, index) {
            let attribute_end = tokens
                .iter()
                .skip(index)
                .position(|(_, token)| *token == Token::Punct(']'))
                .map_or(tokens.len(), |length| index.saturating_add(length));
            index = item_end(&tokens, attribute_end.saturating_add(1));
            continue;
        }
        let decided = match token {
            Token::Word(word) => match word.as_str() {
                "impl" => {
                    impl_header = true;
                    false
                }
                "if" | "while" | "loop" => true,
                "for" => !impl_header && !punct(&tokens, index.saturating_add(1), '<'),
                "matches" => punct(&tokens, index.saturating_add(1), '!'),
                _ => false,
            },
            Token::Punct('{' | ';') => {
                impl_header = false;
                false
            }
            Token::Punct(_) => match operator(&tokens, index) {
                Some(Operator::Settled) => true,
                Some(unsettled @ (Operator::OrEqual | Operator::Strict)) => {
                    let count = candidates
                        .entry((*line, unsettled == Operator::Strict))
                        .or_default();
                    *count = count.saturating_add(1);
                    false
                }
                None => false,
            },
            Token::Number(_) | Token::TupleIndex | Token::Lifetime => false,
        };
        if decided {
            lines.push(*line);
        }
        index = index.saturating_add(1);
    }
    let source: Vec<&str> = text.lines().collect();
    for ((line, strict), count) in candidates {
        let spelt = source.get(line.saturating_sub(1)).map_or(0, |text| {
            if strict {
                spelt_strict(text)
            } else {
                spelt_or_equal(text)
            }
        });
        lines.extend(std::iter::repeat_n(line, count.min(spelt)));
    }
    lines.sort_unstable();
    lines
}

/// Each module of game outside the platform, relative to the repository, with the lines of its
/// decisions.
pub fn scan(root: &Path) -> Result<BTreeMap<String, Vec<usize>>, String> {
    let mut files = Vec::new();
    crate::crate_rules::rust_files(&root.join(GAME), &mut files)?;
    let mut found = BTreeMap::new();
    for file in files {
        let path = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        let in_game = path
            .strip_prefix(&format!("{GAME}/"))
            .unwrap_or(&path)
            .to_owned();
        if test_file(&path) || platform(&in_game) {
            continue;
        }
        let text = fs::read_to_string(&file).map_err(|e| format!("{path}: {e}"))?;
        found.insert(path, decisions(&text));
    }
    Ok(found)
}

pub fn read_baseline(text: Option<&str>) -> Result<Baseline, String> {
    text.map_or_else(
        || Ok(Baseline::new()),
        |text| toml::from_str(text).map_err(|e| format!("{BASELINE}: {e}")),
    )
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The baseline for `found`, keeping each module's recorded leaks from `old`.
pub fn written(found: &BTreeMap<String, Vec<usize>>, old: &Baseline) -> String {
    let mut out = String::from(
        "# The modules of game outside its platform, with the decisions each holds, as\n\
         # `cargo checks game-boundary` counts them, and the behaviour the design review of\n\
         # 2026-11-30 found in each (design-review-game.md, section 4). Each decision is either\n\
         # behaviour for a clean round or dispatch for the loop runner; the list only shrinks.\n\
         # `cargo checks game-boundary --write` rewrites it from the working tree and keeps the\n\
         # leaks of each module it still lists.\n",
    );
    for (path, lines) in found {
        let _ = write!(out, "\n[{}]\ndecisions = {}\n", quoted(path), lines.len());
        let leaks = old.get(path).map(|entry| entry.leaks.as_slice());
        if let Some(leaks) = leaks.filter(|leaks| !leaks.is_empty()) {
            out.push_str("leaks = [\n");
            for leak in leaks {
                let _ = writeln!(out, "    {},", quoted(leak));
            }
            out.push_str("]\n");
        }
    }
    out
}

/// The findings for the modules `found`, the lines the change adds (`added`), the baseline and
/// the baseline at the change's base.
pub fn findings(
    found: &BTreeMap<String, Vec<usize>>,
    added: &BTreeSet<(&str, usize)>,
    baseline: &Baseline,
    at_base: Option<&Baseline>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (path, lines) in found {
        let held = lines.len();
        let new: Vec<String> = lines
            .iter()
            .filter(|line| added.contains(&(path.as_str(), **line)))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(usize::to_string)
            .collect();
        match baseline.get(path) {
            None => out.push(format!(
                "game boundary: {path} is a module outside game's platform. {FIX}"
            )),
            Some(entry) if held > entry.decisions => out.push(format!(
                "game boundary: {path} holds {held} decisions and the baseline lists {}; the \
                 change adds them at lines {}. {FIX}",
                entry.decisions,
                if new.is_empty() {
                    "it moved here".to_owned()
                } else {
                    new.join(", ")
                }
            )),
            Some(entry) if held < entry.decisions => out.push(format!(
                "game boundary: {path} holds {held} decisions and the baseline lists {}: lower \
                 it; {REWRITE}",
                entry.decisions
            )),
            Some(_) => {}
        }
    }
    for path in baseline.keys().filter(|path| !found.contains_key(*path)) {
        out.push(format!(
            "game boundary: the baseline lists {path}, which game no longer holds outside its \
             platform: remove it; {REWRITE}"
        ));
    }
    if let Some(at_base) = at_base {
        for (path, entry) in baseline {
            match at_base.get(path) {
                None => out.push(format!(
                    "game boundary: the baseline adds {path}, and it only shrinks. {FIX}"
                )),
                Some(before) if entry.decisions > before.decisions => out.push(format!(
                    "game boundary: the baseline lists {} decisions in {path}, {} at the base, \
                     and it only shrinks. {FIX}",
                    entry.decisions, before.decisions
                )),
                Some(_) => {}
            }
        }
    }
    out
}

/// The total of the baseline's decisions, for the report.
pub fn total(baseline: &Baseline) -> usize {
    baseline
        .values()
        .fold(0, |sum, entry| sum.saturating_add(entry.decisions))
}

pub fn run(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let base = changes::merge_base(root, base)?;
    let added = changes::added(root, &base, &[GAME])?;
    let found = scan(root)?;
    let current = fs::read_to_string(root.join(BASELINE)).ok();
    let baseline = read_baseline(current.as_deref())?;
    let at_base = changes::file_at(root, &base, BASELINE)?
        .map(|text| read_baseline(Some(&text)))
        .transpose()?;
    Ok(findings(
        &found,
        &changes::places(&added),
        &baseline,
        at_base.as_ref(),
    ))
}

pub fn write(root: &Path) -> Result<Vec<String>, String> {
    let found = scan(root)?;
    let current = fs::read_to_string(root.join(BASELINE)).ok();
    let old = read_baseline(current.as_deref())?;
    let text = written(&found, &old);
    fs::write(root.join(BASELINE), &text).map_err(|e| format!("{BASELINE}: {e}"))?;
    let baseline = read_baseline(Some(&text))?;
    let _ = writeln!(
        std::io::stderr().lock(),
        "game boundary: {} modules, {} decisions",
        baseline.len(),
        total(&baseline)
    );
    Ok(Vec::new())
}

#[cfg(test)]
mod tests;
