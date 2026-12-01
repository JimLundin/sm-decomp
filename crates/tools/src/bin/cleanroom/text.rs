#[cfg(test)]
use std::collections::BTreeSet;

const STOPWORDS: &[&str] = &[
    "a", "an", "the", "of", "to", "if", "is", "are", "was", "be", "been", "and", "or", "for", "in",
    "on", "at", "by", "with", "from", "as", "this", "that", "it", "its", "into", "onto", "than",
    "then", "when", "while", "so", "but", "she", "her", "he", "his", "him", "they", "them",
    "their", "samus", "has", "have", "does", "do", "s", "self", "mut", "let", "fn", "pub", "use",
    "crate", "super", "const", "impl", "struct", "enum", "match", "return", "else", "t",
];

pub fn stem(word: &str) -> String {
    let mut w = word.to_owned();
    for suffix in ["ing", "ed", "es", "s", "e"] {
        let keep = w.len().saturating_sub(suffix.len());
        if w.ends_with(suffix)
            && keep >= if suffix == "ing" { 4 } else { 3 }
            && !(suffix == "ed" && w.ends_with("eed"))
        {
            w.truncate(keep);
            break;
        }
    }
    let bytes = w.as_bytes();
    if let [.., a, b] = bytes
        && a == b
        && !matches!(a, b'l' | b's' | b'z' | b'e' | b'o')
        && bytes.len() > 3
    {
        w.pop();
    }
    w
}

#[derive(Clone, Debug)]
pub struct Word {
    pub stem: String,
    pub line: usize,
    pub joined: bool,
    pub gap: bool,
    pub compound: Option<usize>,
}

fn split_camel(token: &str) -> Vec<String> {
    let chars: Vec<char> = token.chars().collect();
    let mut parts = Vec::new();
    let mut current = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|p| chars.get(p)).copied();
        let next = chars.get(i.saturating_add(1)).copied();
        let boundary = prev.is_some_and(|p| {
            (p.is_lowercase() || p.is_ascii_digit()) && c.is_uppercase()
                || p.is_uppercase() && c.is_uppercase() && next.is_some_and(char::is_lowercase)
        });
        if boundary && !current.is_empty() {
            parts.push(std::mem::take(&mut current));
        }
        current.push(c);
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

const fn breaks(c: char) -> bool {
    matches!(
        c,
        '.' | ','
            | ';'
            | ':'
            | '('
            | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '|'
            | '='
            | '<'
            | '>'
            | '!'
            | '?'
            | '"'
            | '+'
            | '*'
            | '&'
            | '#'
            | '%'
            | '$'
            | '@'
    )
}

pub fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut line = 1usize;
    let mut token = String::new();
    let mut token_line = 1usize;
    let mut broken = true;
    let mut gap = false;
    let mut count = 0usize;
    let mut flush = |token: &mut String, token_line: usize, broken: &mut bool, gap: &mut bool| {
        if token.is_empty() {
            return;
        }
        let parts: Vec<String> = token.split('_').flat_map(split_camel).collect();
        let compound = (parts.len() > 1).then_some(count);
        count = count.wrapping_add(1);
        let mut kept = false;
        for part in parts {
            let lower = part.to_lowercase();
            if lower.chars().any(|c| c.is_ascii_digit()) || STOPWORDS.contains(&lower.as_str()) {
                continue;
            }
            out.push(Word {
                stem: stem(&lower),
                line: token_line,
                joined: !*broken,
                gap: *gap && !kept,
                compound,
            });
            *broken = false;
            kept = true;
        }
        *gap = !kept;
        token.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() || c == '_' {
            if token.is_empty() {
                token_line = line;
            }
            token.push(c);
            continue;
        }
        flush(&mut token, token_line, &mut broken, &mut gap);
        if c == '\'' {
            continue;
        }
        if breaks(c) {
            broken = true;
        }
        if matches!(c, '/' | '\\') {
            gap = true;
        }
        if c == '\n' {
            line = line.saturating_add(1);
        }
    }
    flush(&mut token, token_line, &mut broken, &mut gap);
    out
}

pub fn normalise(phrase: &str) -> String {
    words(phrase)
        .into_iter()
        .map(|w| w.stem)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn ngrams(words: &[Word]) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    for start in 0..words.len() {
        for n in 2..=4usize {
            let Some(end) = start.checked_add(n) else {
                continue;
            };
            let Some(run) = words.get(start..end) else {
                break;
            };
            if run.iter().skip(1).any(|w| !w.joined) {
                break;
            }
            let text = run
                .iter()
                .map(|w| w.stem.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            out.push((start, n, text));
        }
    }
    out
}

pub fn scan_ngrams(words: &[Word]) -> Vec<(usize, usize, String)> {
    ngrams(words)
        .into_iter()
        .filter(|(start, n, _)| {
            let run = words
                .get(*start..start.saturating_add(*n))
                .unwrap_or_default();
            one_identifier(run) || (*n > 2 && run.iter().skip(1).all(|w| !w.gap))
        })
        .collect()
}

pub fn one_identifier(run: &[Word]) -> bool {
    run.first()
        .and_then(|w| w.compound)
        .is_some_and(|t| run.iter().all(|w| w.compound == Some(t)))
}

#[cfg(test)]
pub fn name_ngrams(name: &str) -> BTreeSet<String> {
    ngrams(&words(name))
        .into_iter()
        .map(|(_, _, text)| text)
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tok {
    Ident(String),
    Num(String),
    Punct(char),
    Str,
}

#[derive(Clone, Debug)]
pub struct SpannedToken {
    pub token: Tok,
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

pub fn rust_tokens(src: &str) -> Vec<(Tok, usize)> {
    rust_spans(src)
        .into_iter()
        .map(|t| (t.token, t.line))
        .collect()
}

pub fn rust_spans(src: &str) -> Vec<SpannedToken> {
    let chars: Vec<char> = src.chars().collect();
    let offsets: Vec<usize> = src
        .char_indices()
        .map(|(offset, _)| offset)
        .chain(std::iter::once(src.len()))
        .collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut line = 1usize;
    let at = |i: usize| chars.get(i).copied();
    let offset = |i: usize| offsets.get(i).copied().unwrap_or(src.len());
    while let Some(c) = at(i) {
        let start = i;
        let token_line = line;
        let next = at(i.saturating_add(1));
        if c.is_whitespace() {
            if c == '\n' {
                line = line.saturating_add(1);
            }
            i = i.saturating_add(1);
            continue;
        }
        if c == '/' && next == Some('/') {
            while at(i).is_some_and(|c| c != '\n') {
                i = i.saturating_add(1);
            }
            continue;
        }
        if c == '/' && next == Some('*') {
            i = i.saturating_add(2);
            let mut depth = 1usize;
            while let Some(c) = at(i) {
                if c == '/' && at(i.saturating_add(1)) == Some('*') {
                    depth = depth.saturating_add(1);
                    i = i.saturating_add(2);
                } else if c == '*' && at(i.saturating_add(1)) == Some('/') {
                    depth = depth.saturating_sub(1);
                    i = i.saturating_add(2);
                    if depth == 0 {
                        break;
                    }
                } else {
                    if c == '\n' {
                        line = line.saturating_add(1);
                    }
                    i = i.saturating_add(1);
                }
            }
            continue;
        }
        let token = if let Some(end) = string_literal_end(&chars, i) {
            line = line.saturating_add(
                chars
                    .get(i..end)
                    .unwrap_or_default()
                    .iter()
                    .filter(|c| **c == '\n')
                    .count(),
            );
            i = end;
            Tok::Str
        } else if let Some(end) = char_literal_end(&chars, i) {
            i = end;
            continue;
        } else if c.is_alphabetic() || c == '_' || c.is_ascii_digit() {
            i = i.saturating_add(1);
            while at(i).is_some_and(|c| c.is_alphanumeric() || c == '_') {
                i = i.saturating_add(1);
            }
            let text = src
                .get(offset(start)..offset(i))
                .unwrap_or_default()
                .to_owned();
            if c.is_ascii_digit() {
                Tok::Num(text)
            } else {
                Tok::Ident(text)
            }
        } else {
            i = i.saturating_add(1);
            Tok::Punct(c)
        };
        out.push(SpannedToken {
            token,
            line: token_line,
            start: offset(start),
            end: offset(i),
        });
    }
    out
}

fn string_literal_end(chars: &[char], start: usize) -> Option<usize> {
    let at = |i: usize| chars.get(i).copied();
    let c = at(start)?;
    let next = at(start.saturating_add(1));
    let raw_start = if matches!(c, 'b' | 'c') && next == Some('r') {
        start.saturating_add(1)
    } else {
        start
    };
    let mut quote = raw_start.saturating_add(1);
    if at(raw_start) == Some('r') {
        while at(quote) == Some('#') {
            quote = quote.saturating_add(1);
        }
    }
    let raw = at(raw_start) == Some('r') && at(quote) == Some('"');
    let ordinary_quote = if matches!(c, 'b' | 'c') && next == Some('"') {
        start.saturating_add(1)
    } else {
        start
    };
    if raw {
        let hashes = quote.saturating_sub(raw_start.saturating_add(1));
        let mut end = quote.saturating_add(1);
        while let Some(c) = at(end) {
            if c == '"' && (1..=hashes).all(|n| at(end.saturating_add(n)) == Some('#')) {
                return Some(end.saturating_add(hashes.saturating_add(1)));
            }
            end = end.saturating_add(1);
        }
        Some(chars.len())
    } else if at(ordinary_quote) == Some('"') {
        let mut end = ordinary_quote.saturating_add(1);
        while let Some(c) = at(end) {
            end = end.saturating_add(1);
            if c == '\\' {
                end = end.saturating_add(1);
            } else if c == '"' {
                return Some(end);
            }
        }
        Some(chars.len())
    } else {
        None
    }
}

fn char_literal_end(chars: &[char], start: usize) -> Option<usize> {
    let quote = if chars.get(start) == Some(&'b') {
        start.checked_add(1)?
    } else {
        start
    };
    if chars.get(quote) != Some(&'\'') {
        return None;
    }
    let value = quote.checked_add(1)?;
    let end = if chars.get(value) == Some(&'\\') {
        let escape = value.checked_add(1)?;
        match chars.get(escape)? {
            'x' => escape.checked_add(3)?,
            'u' if chars.get(escape.checked_add(1)?) == Some(&'{') => {
                let close = chars
                    .get(escape.checked_add(2)?..)?
                    .iter()
                    .position(|c| *c == '}')?;
                escape.checked_add(close)?.checked_add(3)?
            }
            _ => escape.checked_add(1)?,
        }
    } else {
        value.checked_add(1)?
    };
    (chars.get(end) == Some(&'\'')).then(|| end.saturating_add(1))
}

pub fn literal(text: &str) -> Option<u32> {
    let clean: String = text.chars().filter(|&c| c != '_').collect();
    let (digits, radix) = clean.strip_prefix("0x").map_or_else(
        || {
            clean
                .strip_prefix("0b")
                .map_or((clean.as_str(), 10), |d| (d, 2))
        },
        |d| (d, 16),
    );
    let end = digits.find(['u', 'i']).unwrap_or(digits.len());
    u32::from_str_radix(digits.get(..end)?, radix).ok()
}

#[cfg(test)]
mod tests;
