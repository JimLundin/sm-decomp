use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::changes;

const GAME: &str = "crates/game/src/";
pub const BASELINE: &str = "crates/tools/src/bin/checks/literals.toml";

const ITEMS: [&str; 9] = [
    "fn", "const", "static", "struct", "enum", "union", "trait", "mod", "type",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Token {
    Word(String),
    Number(String),
    TupleIndex,
    Lifetime,
    Punct(char),
    /// A plain string literal's source text, kept only by [`lex_strings`].
    Text(String),
}

struct Lexer<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    text: &'a str,
    line: usize,
    tokens: Vec<(usize, Token)>,
    strings: bool,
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

    fn string(&mut self) -> String {
        let mut text = String::new();
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    text.push(c);
                    text.extend(self.bump());
                }
                '"' => break,
                _ => text.push(c),
            }
        }
        text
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
        } else if matches!(word.as_str(), "b" | "c") && self.peek() == Some('"') {
            self.bump();
            self.string();
        } else if word == "b" && self.peek() == Some('\'') {
            self.bump();
            self.quote();
        } else {
            self.tokens.push((line, Token::Word(word)));
        }
    }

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

pub fn lex(text: &str) -> Vec<(usize, Token)> {
    lexed(text, false)
}

/// The tokens of [`lex`] with each plain string literal kept as a [`Token::Text`].
pub fn lex_strings(text: &str) -> Vec<(usize, Token)> {
    lexed(text, true)
}

fn lexed(text: &str, strings: bool) -> Vec<(usize, Token)> {
    let mut lexer = Lexer {
        chars: text.char_indices().peekable(),
        text,
        line: 1,
        tokens: Vec::new(),
        strings,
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
                let text = lexer.string();
                if lexer.strings {
                    lexer.tokens.push((line, Token::Text(text)));
                }
            }
            '\'' => {
                lexer.bump();
                lexer.quote();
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
    lexer.tokens
}

fn left_out(literal: &str) -> bool {
    let digits: String = literal
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '_')
        .collect();
    let suffix = literal.get(digits.len()..).unwrap_or_default();
    (suffix.is_empty() || suffix.starts_with(['u', 'i']))
        && matches!(digits.replace('_', "").as_str(), "0" | "1")
}

#[derive(Debug, PartialEq, Eq)]
pub struct Literal {
    pub line: usize,
    pub item: String,
    pub spelling: String,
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
            Token::TupleIndex | Token::Text(_) => continue,
        };
        if last_word && word {
            name.push(' ');
        }
        name.push_str(text);
        last_word = word;
    }
    name
}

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
                    Token::Number(_) | Token::TupleIndex | Token::Lifetime | Token::Text(_) => {
                        false
                    }
                })
        })
    };
    words(&["#", "[", "cfg", "(", "test", ")", "]"]) || words(&["#", "[", "test", "]"])
}

fn literals(text: &str) -> Vec<Literal> {
    outside_tests(&lex(text), |token| match token {
        Token::Number(spelling) if !left_out(spelling) => Some(spelling.clone()),
        Token::Word(_)
        | Token::Number(_)
        | Token::TupleIndex
        | Token::Lifetime
        | Token::Punct(_)
        | Token::Text(_) => None,
    })
}

/// Each token outside test code that `pick` spells, with the items it lies in.
pub fn outside_tests(
    tokens: &[(usize, Token)],
    pick: impl Fn(&Token) -> Option<String>,
) -> Vec<Literal> {
    let mut found = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut pending: Option<Pending> = None;
    let mut nest = 0_usize;
    let mut test_next = false;
    for (index, (line, token)) in tokens.iter().enumerate() {
        let in_test = frames.last().is_some_and(|frame| frame.test);
        match token {
            Token::Punct('#') if test_attribute(tokens, index) => test_next = true,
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
                if let Some(name) = item_name(tokens, index) {
                    pending = Some(Pending {
                        name,
                        test: in_test || test_next,
                        nest,
                    });
                    test_next = false;
                }
            }
            Token::Word(_)
            | Token::Number(_)
            | Token::TupleIndex
            | Token::Lifetime
            | Token::Text(_)
            | Token::Punct(_) => {}
        }
        if !in_test
            && !pending.as_ref().is_some_and(|p| p.test)
            && let Some(spelling) = pick(token)
        {
            let item = frames
                .iter()
                .filter_map(|frame| frame.name.as_deref())
                .chain(pending.as_ref().map(|p| p.name.as_str()))
                .collect::<Vec<_>>()
                .join("::");
            found.push(Literal {
                line: *line,
                item,
                spelling,
            });
        }
    }
    found
}

type Found = BTreeMap<(String, String, String), Vec<usize>>;

type Baseline = BTreeMap<String, BTreeMap<String, BTreeMap<String, usize>>>;

fn covered(path: &str) -> bool {
    path.strip_prefix(GAME).is_some_and(|local| {
        !matches!(
            local.split('/').next(),
            Some("exact" | "exact.rs" | "state" | "state.rs")
        ) && !changes::test_file(path)
    })
}

fn collect_file(found: &mut Found, path: &str, text: &str) {
    for literal in literals(text) {
        found
            .entry((path.to_owned(), literal.item, literal.spelling))
            .or_default()
            .push(literal.line);
    }
}

fn scan(root: &Path) -> Result<Found, String> {
    let mut files = Vec::new();
    crate::crate_rules::rust_files(&root.join(GAME), &mut files)?;
    let mut found: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for file in files {
        let path = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        if covered(&path) {
            let text = fs::read_to_string(&file).map_err(|e| format!("{path}: {e}"))?;
            collect_file(&mut found, &path, &text);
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

fn baseline_for(found: &Found) -> Baseline {
    let mut baseline = Baseline::new();
    for ((path, item, spelling), lines) in found {
        baseline
            .entry(path.clone())
            .or_default()
            .entry(item.clone())
            .or_default()
            .insert(spelling.clone(), lines.len());
    }
    baseline
}

fn written(found: &Found) -> String {
    let mut out = String::from(
        "# Game's numeric literals outside exact, state and tests,\n\
         # by file, then item, then spelling with its count. Counts by spelling cannot grow\n\
         # relative to the same scope at the merge base.\n\
         # `cargo checks literals --write` rewrites it from the working tree.\n",
    );
    for (path, items) in baseline_for(found) {
        let _ = write!(out, "\n[{}]\n", quoted(&path));
        for (item, spellings) in items {
            let counts: Vec<String> = spellings
                .iter()
                .map(|(spelling, count)| format!("{} = {count}", quoted(spelling)))
                .collect();
            let _ = writeln!(out, "{} = {{ {} }}", quoted(&item), counts.join(", "));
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
    at_base: &Baseline,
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
    out
}

pub fn run(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let base = changes::merge_base(root, base)?;
    let added = changes::added(root, &base, &[GAME])?;
    let found = scan(root)?;
    let current = fs::read_to_string(root.join(BASELINE)).ok();
    let baseline = read_baseline(current.as_deref())?;
    let mut at_base = Found::new();
    for (path, text) in changes::files_at(root, &base, &[GAME])? {
        if covered(&path) {
            collect_file(&mut at_base, &path, &text);
        }
    }
    Ok(findings(
        &found,
        &changes::places(&added),
        &baseline,
        &baseline_for(&at_base),
    ))
}

pub fn write(root: &Path) -> Result<Vec<String>, String> {
    let path = root.join(BASELINE);
    fs::write(&path, written(&scan(root)?)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Vec::new())
}

#[cfg(test)]
mod tests;
