//! Numeric literals a change adds to the game's production code. A literal there decides
//! behaviour that belongs to a clean model's Rules or data, so a new one fails unless the
//! committed baseline of the literals already there lists it. The baseline only shrinks.
//!
//! A literal is keyed by its file, the items enclosing it (`impl Arrival::const MUSIC_WAITS`) and
//! its spelling, so moving lines within an item keeps its entry. Two kinds are left out:
//! - decimal `0` and `1`, with or without a type suffix: they start counts, index the first
//!   element and step by one far more often than they carry a game value, and listing each would
//!   bury the baseline. A behaviour value of 0 or 1 is still caught where it is copied from
//!   verify, by the copy check.
//! - the schema pins (`const SCHEMA`, `const SHAPE`): hashes of a type's layout, not values.
//! - test code: `#[cfg(test)]` or `#[test]` items and the `tests.rs` and `tests/` files of
//!   production, which hold only `#[cfg(test)]` modules. Tests state expected values; they never
//!   reach the shipped game.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::changes;

const PRODUCTION: &str = "crates/game/src/production";
pub const BASELINE: &str = "crates/tools/src/bin/checks/literals.toml";

/// The canonical crate's schema pins: hashes of a type's layout that its pin test recomputes,
/// changed with every field and never a game value.
const PINS: [&str; 2] = ["const SCHEMA", "const SHAPE"];

const ITEMS: [&str; 9] = [
    "fn", "const", "static", "struct", "enum", "union", "trait", "mod", "type",
];

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Number(String),
    TupleIndex,
    Lifetime,
    Punct(char),
}

struct Lexer<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    text: &'a str,
    line: usize,
    tokens: Vec<(usize, Token)>,
    /// The first and last line of each string literal, which leaves no token.
    texts: Vec<(usize, usize)>,
}

impl Lexer<'_> {
    fn bump(&mut self) -> Option<char> {
        let (_, c) = self.chars.next()?;
        if c == '\n' {
            self.line = self.line.saturating_add(1);
        }
        Some(c)
    }

    fn peek(&mut self) -> Option<char> {
        self.chars.peek().map(|&(_, c)| c)
    }

    fn peek_second(&self) -> Option<char> {
        self.text
            .get(self.chars.clone().next()?.0..)?
            .chars()
            .nth(1)
    }

    /// Whether `#`s then `"` follow, opening a raw string, rather than a raw identifier.
    fn raw_string_ahead(&self) -> bool {
        self.chars.clone().map(|(_, c)| c).find(|&c| c != '#') == Some('"')
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> String {
        let mut taken = String::new();
        while let Some(c) = self.peek().filter(|&c| keep(c)) {
            taken.push(c);
            self.bump();
        }
        taken
    }

    fn skip_until(&mut self, end: &str) {
        let mut seen = String::new();
        while let Some(c) = self.bump() {
            seen.push(c);
            if seen.ends_with(end) {
                return;
            }
        }
    }

    fn string(&mut self) {
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    self.bump();
                }
                '"' => return,
                _ => {}
            }
        }
    }

    fn block_comment(&mut self) {
        let mut depth = 1_usize;
        let mut last = '\0';
        while let Some(c) = self.bump() {
            match (last, c) {
                ('/', '*') => {
                    depth = depth.saturating_add(1);
                    last = '\0';
                }
                ('*', '/') => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return;
                    }
                    last = '\0';
                }
                _ => last = c,
            }
        }
    }

    fn word(&mut self) {
        let line = self.line;
        let word = self.take_while(|c| c.is_alphanumeric() || c == '_');
        if matches!(word.as_str(), "r" | "br" | "cr") && self.raw_string_ahead() {
            let hashes = self.take_while(|c| c == '#');
            self.bump();
            self.skip_until(&format!("\"{hashes}"));
            self.texts.push((line, self.line));
        } else if matches!(word.as_str(), "b" | "c") && self.peek() == Some('"') {
            self.bump();
            self.string();
            self.texts.push((line, self.line));
        } else if word == "b" && self.peek() == Some('\'') {
            self.bump();
            self.quote();
        } else {
            self.tokens.push((line, Token::Word(word)));
        }
    }

    /// After a `'`: a character literal, skipped, or a lifetime.
    fn quote(&mut self) {
        if self.peek() == Some('\\') {
            self.bump();
            self.bump();
            self.take_while(|c| c != '\'');
            self.bump();
        } else if self.peek_second() == Some('\'') {
            self.bump();
            self.bump();
        } else {
            self.take_while(|c| c.is_alphanumeric() || c == '_');
            self.tokens.push((self.line, Token::Lifetime));
        }
    }

    fn number(&mut self, start: usize) {
        let line = self.line;
        let before = self.text.get(..start).unwrap_or_default();
        if before.ends_with('.') && !before.ends_with("..") {
            self.take_while(|c| c.is_ascii_digit());
            self.tokens.push((line, Token::TupleIndex));
            return;
        }
        let mut number = self.take_while(|c| c.is_ascii_alphanumeric() || c == '_');
        if self.peek() == Some('.') && self.peek_second().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            number.push('.');
            number.push_str(&self.take_while(|c| c.is_ascii_alphanumeric() || c == '_'));
        }
        self.tokens.push((line, Token::Number(number)));
    }
}

fn lex(text: &str) -> Vec<(usize, Token)> {
    lexed(text).tokens
}

/// The lines of a Rust file that hold code: a token or part of a string literal, so blank lines
/// and lines holding only comments don't count.
pub fn code_lines(text: &str) -> usize {
    let lexer = lexed(text);
    let mut lines: BTreeSet<usize> = lexer.tokens.iter().map(|(line, _)| *line).collect();
    for (first, last) in lexer.texts {
        lines.extend(first..=last);
    }
    lines.len()
}

fn lexed(text: &str) -> Lexer<'_> {
    let mut lexer = Lexer {
        chars: text.char_indices().peekable(),
        text,
        line: 1,
        tokens: Vec::new(),
        texts: Vec::new(),
    };
    while let Some(&(start, c)) = lexer.chars.peek() {
        match c {
            '/' if lexer.peek_second() == Some('/') => {
                lexer.take_while(|c| c != '\n');
            }
            '/' if lexer.peek_second() == Some('*') => {
                lexer.bump();
                lexer.bump();
                lexer.block_comment();
            }
            '"' => {
                let line = lexer.line;
                lexer.bump();
                lexer.string();
                lexer.texts.push((line, lexer.line));
            }
            '\'' => {
                let line = lexer.line;
                lexer.bump();
                lexer.quote();
                lexer.texts.push((line, lexer.line));
            }
            c if c.is_ascii_digit() => lexer.number(start),
            c if c.is_alphabetic() || c == '_' => lexer.word(),
            c => {
                lexer.bump();
                if !c.is_whitespace() {
                    lexer.tokens.push((lexer.line, Token::Punct(c)));
                }
            }
        }
    }
    lexer
}

/// Decimal 0 or 1, with or without a type suffix: left out, as the module says.
fn left_out(literal: &str) -> bool {
    let digits: String = literal
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '_')
        .collect();
    let suffix = literal.get(digits.len()..).unwrap_or_default();
    (suffix.is_empty() || suffix.starts_with(['u', 'i']))
        && matches!(digits.replace('_', "").as_str(), "0" | "1")
}

/// One literal: its line, the items enclosing it and its spelling.
#[derive(Debug, PartialEq, Eq)]
struct Literal {
    line: usize,
    item: String,
    spelling: String,
}

struct Frame {
    name: Option<String>,
    test: bool,
}

struct Pending {
    name: String,
    test: bool,
    nest: usize,
}

fn spoken(tokens: &[(usize, Token)]) -> String {
    let mut name = String::new();
    let mut last_word = false;
    for (_, token) in tokens {
        let (text, word) = match token {
            Token::Word(word) | Token::Number(word) => (word.as_str(), true),
            Token::Punct(c) => {
                name.push(*c);
                last_word = false;
                continue;
            }
            Token::Lifetime => ("'_", true),
            Token::TupleIndex => continue,
        };
        if last_word && word {
            name.push(' ');
        }
        name.push_str(text);
        last_word = word;
    }
    name
}

/// The name an item keyword at `index` starts, if it starts an item.
fn item_name(tokens: &[(usize, Token)], index: usize) -> Option<String> {
    let (_, Token::Word(keyword)) = tokens.get(index)? else {
        return None;
    };
    let next = tokens.get(index.saturating_add(1)).map(|(_, token)| token);
    if keyword == "impl" {
        let end = tokens
            .iter()
            .skip(index)
            .position(|(_, token)| {
                matches!(token, Token::Punct('{' | ';')) || *token == Token::Word("where".into())
            })
            .map_or(tokens.len(), |length| index.saturating_add(length));
        return Some(spoken(tokens.get(index..end)?));
    }
    if keyword == "const" && next == Some(&Token::Word("fn".into())) {
        return item_name(tokens, index.saturating_add(1));
    }
    match next {
        Some(Token::Word(name)) if ITEMS.contains(&keyword.as_str()) => {
            Some(format!("{keyword} {name}"))
        }
        _ => None,
    }
}

fn test_attribute(tokens: &[(usize, Token)], index: usize) -> bool {
    let words = |expected: &[&str]| {
        expected.iter().enumerate().all(|(offset, want)| {
            tokens
                .get(index.saturating_add(offset))
                .is_some_and(|(_, token)| match token {
                    Token::Word(word) => word == want,
                    Token::Punct(c) => want.len() == 1 && want.starts_with(*c),
                    Token::Number(_) | Token::TupleIndex | Token::Lifetime => false,
                })
        })
    };
    words(&["#", "[", "cfg", "(", "test", ")", "]"]) || words(&["#", "[", "test", "]"])
}

/// The literals outside test code in one file's text, each with its enclosing items.
fn literals(text: &str) -> Vec<Literal> {
    let tokens = lex(text);
    let mut found = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut pending: Option<Pending> = None;
    let mut nest = 0_usize;
    let mut test_next = false;
    for (index, (line, token)) in tokens.iter().enumerate() {
        let in_test = frames.last().is_some_and(|frame| frame.test);
        match token {
            Token::Punct('#') if test_attribute(&tokens, index) => test_next = true,
            Token::Punct('(' | '[') => nest = nest.saturating_add(1),
            Token::Punct(')' | ']') => nest = nest.saturating_sub(1),
            Token::Punct('{') => {
                let opened = pending.take();
                frames.push(Frame {
                    test: in_test || opened.as_ref().is_some_and(|p| p.test) || test_next,
                    name: opened.map(|p| p.name),
                });
                test_next = false;
            }
            Token::Punct('}') => {
                frames.pop();
                test_next = false;
            }
            Token::Punct(';') => {
                if pending.as_ref().is_some_and(|p| p.nest == nest) {
                    pending = None;
                }
                test_next = false;
            }
            Token::Word(_) if pending.is_none() => {
                if let Some(name) = item_name(&tokens, index) {
                    pending = Some(Pending {
                        name,
                        test: in_test || test_next,
                        nest,
                    });
                    test_next = false;
                }
            }
            Token::Number(spelling)
                if !in_test && !pending.as_ref().is_some_and(|p| p.test) && !left_out(spelling) =>
            {
                let item = frames
                    .iter()
                    .filter_map(|frame| frame.name.as_deref())
                    .chain(pending.as_ref().map(|p| p.name.as_str()))
                    .collect::<Vec<_>>()
                    .join("::");
                if PINS.iter().any(|pin| item.ends_with(pin)) {
                    continue;
                }
                found.push(Literal {
                    line: *line,
                    item,
                    spelling: spelling.clone(),
                });
            }
            Token::Word(_)
            | Token::Number(_)
            | Token::TupleIndex
            | Token::Lifetime
            | Token::Punct(_) => {}
        }
    }
    found
}

/// Production's literals by file, item and spelling, with their lines.
type Found = BTreeMap<(String, String, String), Vec<usize>>;

/// The baseline: file, then items, then each literal's spelling with its count.
type Baseline = BTreeMap<String, BTreeMap<String, BTreeMap<String, usize>>>;

fn test_file(path: &str) -> bool {
    path.ends_with("/tests.rs") || path.contains("/tests/")
}

/// Every production literal in the working tree, by file, item and spelling, with its lines.
fn scan(root: &Path) -> Result<Found, String> {
    let mut files = Vec::new();
    crate::crate_rules::rust_files(&root.join(PRODUCTION), &mut files)?;
    let mut found: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for file in files {
        let path = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        if test_file(&path) {
            continue;
        }
        let text = fs::read_to_string(&file).map_err(|e| format!("{path}: {e}"))?;
        for literal in literals(&text) {
            found
                .entry((path.clone(), literal.item, literal.spelling))
                .or_default()
                .push(literal.line);
        }
    }
    Ok(found)
}

fn read_baseline(text: Option<&str>) -> Result<Baseline, String> {
    text.map_or_else(
        || Ok(Baseline::new()),
        |text| toml::from_str(text).map_err(|e| format!("{BASELINE}: {e}")),
    )
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn written(found: &Found) -> String {
    let mut baseline = Baseline::new();
    for ((path, item, spelling), lines) in found {
        baseline
            .entry(path.clone())
            .or_default()
            .entry(item.clone())
            .or_default()
            .insert(spelling.clone(), lines.len());
    }
    let mut out = String::from(
        "# The numeric literals in game's production code that predate `cargo checks literals`,\n\
         # by file, then item, then spelling with its count. Each one is behaviour to move into a\n\
         # clean model's Rules or data through an observer round; the list only shrinks.\n\
         # `cargo checks literals --write` rewrites it from the working tree.\n",
    );
    for (path, items) in &baseline {
        let _ = write!(out, "\n[{}]\n", quoted(path));
        for (item, spellings) in items {
            let counts: Vec<String> = spellings
                .iter()
                .map(|(spelling, count)| format!("{} = {count}", quoted(spelling)))
                .collect();
            let _ = writeln!(out, "{} = {{ {} }}", quoted(item), counts.join(", "));
        }
    }
    out
}

fn allowed(baseline: &Baseline, path: &str, item: &str, spelling: &str) -> usize {
    baseline
        .get(path)
        .and_then(|items| items.get(item))
        .and_then(|spellings| spellings.get(spelling))
        .copied()
        .unwrap_or(0)
}

fn totals(baseline: &Baseline) -> BTreeMap<&str, usize> {
    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    for (spelling, count) in baseline.values().flat_map(BTreeMap::values).flatten() {
        let total = totals.entry(spelling).or_default();
        *total = total.saturating_add(*count);
    }
    totals
}

const MOVE: &str = "move the value into the clean model's Rules or data through an observer round";
const REWRITE: &str = "`cargo checks literals --write` rewrites the baseline";

fn findings(
    found: &Found,
    added: &BTreeSet<(&str, usize)>,
    baseline: &Baseline,
    at_base: Option<&Baseline>,
) -> Vec<String> {
    let mut out = Vec::new();
    for ((path, item, spelling), lines) in found {
        let limit = allowed(baseline, path, item, spelling);
        if lines.len() <= limit {
            continue;
        }
        let new: Vec<_> = lines
            .iter()
            .filter(|&&line| added.contains(&(path.as_str(), line)))
            .collect();
        for line in &new {
            out.push(format!(
                "literal: {path}:{line}: `{spelling}` in `{item}` is new behaviour: {MOVE}. If the \
                 line only moved, {REWRITE}"
            ));
        }
        if new.is_empty() {
            out.push(format!(
                "literal baseline: {path}: `{item}` holds {} `{spelling}` and the baseline lists \
                 {limit}: {REWRITE}",
                lines.len()
            ));
        }
    }
    for (path, items) in baseline {
        for (item, spellings) in items {
            for (spelling, &count) in spellings {
                let held = found
                    .get(&(path.clone(), item.clone(), spelling.clone()))
                    .map_or(0, Vec::len);
                if count > held {
                    out.push(format!(
                        "literal baseline: {path}: `{item}` holds {held} `{spelling}` and the \
                         baseline lists {count}: lower it; {REWRITE}"
                    ));
                }
            }
        }
    }
    if let Some(at_base) = at_base {
        let before = totals(at_base);
        for (spelling, count) in totals(baseline) {
            let was = before.get(spelling).copied().unwrap_or(0);
            if count > was {
                out.push(format!(
                    "literal baseline: lists `{spelling}` {count} times, {was} at the base: the \
                     baseline only shrinks; {MOVE}"
                ));
            }
        }
    }
    out
}

pub fn run(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let base = changes::merge_base(root, base)?;
    let added = changes::added(root, &base, &[PRODUCTION])?;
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
    let path = root.join(BASELINE);
    fs::write(&path, written(&scan(root)?)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> Vec<(usize, String, String)> {
        literals(text)
            .into_iter()
            .map(|l| (l.line, l.item, l.spelling))
            .collect()
    }

    #[test]
    fn each_literal_is_named_by_its_items_and_test_code_zero_and_one_are_left_out() {
        let text = r#"
impl Arrival {
    const MUSIC_WAITS: u8 = 20;
    pub const fn step(self, x: &'static str) -> [u8; 4] {
        let s = "7 in a string"; let r = br"8 raw"; let c = '9'; let b = b'\x0A';
        // 10 in a comment
        /* 11 /* nested */ 12 */
        let t = self.0 + 1 + 0u8 + 1_u16 + 0x01;
        for i in 0..32 { t = t.max(2.5) }
    }
}
const LAYOUT: [[u8; 2]; 2] = [[3, 4], [5, 6]];
impl Pinned for P { const SHAPE: u64 = 0x9BB6_E1C1_0FE4_AE6A; }
#[cfg(test)]
mod tests {
    #[test]
    fn a() { assert_eq!(f(), 99); }
}
#[cfg(test)]
mod more;
fn after() { let x = 77; }
"#;
        let item = |s: &str| s.to_owned();
        assert_eq!(
            shown(text),
            [
                (3, item("impl Arrival::const MUSIC_WAITS"), item("20")),
                (4, item("impl Arrival::fn step"), item("4")),
                (8, item("impl Arrival::fn step"), item("0x01")),
                (9, item("impl Arrival::fn step"), item("32")),
                (9, item("impl Arrival::fn step"), item("2.5")),
                (12, item("const LAYOUT"), item("2")),
                (12, item("const LAYOUT"), item("2")),
                (12, item("const LAYOUT"), item("3")),
                (12, item("const LAYOUT"), item("4")),
                (12, item("const LAYOUT"), item("5")),
                (12, item("const LAYOUT"), item("6")),
                (21, item("fn after"), item("77")),
            ]
        );
    }

    fn found(entries: &[(&str, &str, &str, &[usize])]) -> Found {
        entries
            .iter()
            .map(|(p, i, s, lines)| {
                (
                    ((*p).to_owned(), (*i).to_owned(), (*s).to_owned()),
                    lines.to_vec(),
                )
            })
            .collect()
    }

    #[test]
    fn a_new_literal_fails_on_its_added_line_and_the_baseline_holds_the_rest() {
        let now = found(&[
            ("a.rs", "fn a", "20", &[3, 9]),
            ("a.rs", "fn b", "7", &[12]),
        ]);
        let baseline = read_baseline(Some(&written(&found(&[
            ("a.rs", "fn a", "20", &[3]),
            ("a.rs", "fn b", "7", &[2]),
        ]))))
        .unwrap();
        let added = BTreeSet::from([("a.rs", 9), ("a.rs", 12)]);
        assert_eq!(
            findings(&now, &added, &baseline, Some(&baseline)),
            [format!(
                "literal: a.rs:9: `20` in `fn a` is new behaviour: {MOVE}. If the line only \
                 moved, {REWRITE}"
            )]
        );
    }

    #[test]
    fn the_baseline_lowers_with_the_code_and_never_grows() {
        let now = found(&[("a.rs", "fn a", "20", &[3])]);
        let grown = read_baseline(Some(&written(&found(&[
            ("a.rs", "fn a", "20", &[3]),
            ("a.rs", "fn c", "5", &[1]),
        ]))))
        .unwrap();
        let at_base =
            read_baseline(Some(&written(&found(&[("a.rs", "fn a", "20", &[3])])))).unwrap();
        assert_eq!(
            findings(&now, &BTreeSet::new(), &grown, Some(&at_base)),
            [
                format!(
                    "literal baseline: a.rs: `fn c` holds 0 `5` and the baseline lists 1: lower \
                     it; {REWRITE}"
                ),
                format!(
                    "literal baseline: lists `5` 1 times, 0 at the base: the baseline only \
                     shrinks; {MOVE}"
                ),
            ]
        );
        assert_eq!(
            findings(&now, &BTreeSet::new(), &at_base, Some(&at_base)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_raw_string_ends_at_its_own_hashes() {
        assert_eq!(
            shown("const A: u8 = { r##\"5 \"# 6\"##; 7 };"),
            [(1, "const A".to_owned(), "7".to_owned())]
        );
    }

    #[test]
    fn only_production_test_files_are_left_out() {
        assert!(test_file("crates/game/src/production/played/tests.rs"));
        assert!(test_file("crates/game/src/production/tests/weapons.rs"));
        assert!(!test_file("crates/game/src/production/played/contests.rs"));
    }
}
