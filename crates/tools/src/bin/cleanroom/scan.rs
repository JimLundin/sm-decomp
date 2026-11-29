//! Checks 1 to 3 over any text: addresses, names and (in Rust) shapes.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::lexicon::{self, Lexicon};
use crate::salted;
use crate::text::{self, Tok};

/// What a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// `$BB:OOOO`, `$OOOO`, `0xBB, 0xOOOO`, a `bank NN`, an address constructor.
    AddressForm,
    /// A hex token that is a known WRAM or routine address.
    AddressKnown,
    /// An n-gram of the original's routine and variable names.
    Name,
    /// An enum whose variants follow a known code table's order.
    EnumOrder,
    /// A struct field the decoder fills from one word as is.
    RamField,
    /// A spec entry whose source is one routine (counted, gated by share).
    SingleRoutine,
    /// A public model function that maps onto one routine.
    EntryPoint,
    /// A pointer to a forbidden source: the bank logs, the decode notes, the old code.
    Route,
}

impl Class {
    pub const ALL: [Self; 8] = [
        Self::AddressForm,
        Self::AddressKnown,
        Self::Name,
        Self::EnumOrder,
        Self::RamField,
        Self::SingleRoutine,
        Self::EntryPoint,
        Self::Route,
    ];
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::AddressForm => "address-form",
            Self::AddressKnown => "address-known",
            Self::Name => "name",
            Self::EnumOrder => "enum-order",
            Self::RamField => "ram-field",
            Self::SingleRoutine => "single-routine",
            Self::EntryPoint => "entry-point",
            Self::Route => "route",
        })
    }
}

/// One finding: where, what, and the scanned text's own words (never the lexicon's).
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub class: Class,
    pub detail: String,
}

/// The reviewed player vocabulary: whole phrases, and single words any phrase may be made of.
pub struct Allow {
    phrases: BTreeSet<String>,
    words: BTreeSet<String>,
}

impl Allow {
    pub fn parse(src: &str) -> Self {
        let mut phrases = BTreeSet::new();
        let mut words = BTreeSet::new();
        for line in src.lines() {
            let entry = line.split('#').next().unwrap_or_default().trim();
            let norm = text::normalise(entry);
            if norm.is_empty() {
                continue;
            }
            if norm.contains(' ') {
                phrases.insert(norm);
            } else {
                words.insert(norm);
            }
        }
        Self { phrases, words }
    }

    fn passes(&self, gram: &str, identifier: bool) -> bool {
        self.phrases.contains(gram)
            || (!identifier && gram.split(' ').all(|w| self.words.contains(w)))
    }
}

const fn hex(c: char) -> bool {
    c.is_ascii_hexdigit()
}

fn hex_run(chars: &[char], from: usize) -> usize {
    chars.iter().skip(from).take_while(|&&c| hex(c)).count()
}

/// Check 1 on one line.
fn addresses(lex: &Lexicon, line: &str, mut push: impl FnMut(Class, String)) {
    let chars: Vec<char> = line.chars().collect();
    let lower = line.to_lowercase();
    for marker in ["romaddress::new(", "source::bank(", "lorom::", "lorom("] {
        if lower.contains(marker) {
            push(
                Class::AddressForm,
                marker.trim_end_matches(['(', ':']).to_owned(),
            );
        }
    }
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '$')
        .collect();
    for pair in words.windows(2) {
        if let [first, second] = pair
            && (*first == "bank" || *first == "banks")
            && second.trim_start_matches('$').len() == 2
            && second.trim_start_matches('$').chars().all(hex)
        {
            push(Class::AddressForm, format!("bank {second}"));
        }
    }
    let mut i = 0usize;
    while let Some(&c) = chars.get(i) {
        let prev = i.checked_sub(1).and_then(|p| chars.get(p)).copied();
        let word_start = !prev.is_some_and(|p| p.is_alphanumeric() || p == '_' || p == '.');
        let (prefix, start) = if c == '$' {
            ("$", i.saturating_add(1))
        } else if c == '0' && chars.get(i.saturating_add(1)) == Some(&'x') && word_start {
            ("0x", i.saturating_add(2))
        } else if word_start && hex(c) {
            ("", i)
        } else {
            i = i.saturating_add(1);
            continue;
        };
        let run = hex_run(&chars, start);
        let end = start.saturating_add(run);
        let after = chars.get(end).copied();
        let token: String = chars.get(start..end).unwrap_or_default().iter().collect();
        i = end.max(i.saturating_add(1));
        if after.is_some_and(|a| a.is_alphanumeric() || a == '_' || a == '.') && after != Some(':')
        {
            continue;
        }
        if prefix == "$"
            && run == 2
            && after == Some(':')
            && hex_run(&chars, end.saturating_add(1)) == 4
        {
            push(Class::AddressForm, format!("${token}:"));
            i = end.saturating_add(5);
            continue;
        }
        if prefix == "$" && run >= 4 {
            push(Class::AddressForm, format!("${token}"));
            continue;
        }
        if prefix == "0x" && run == 2 {
            let rest: String = chars.iter().skip(end).collect();
            let rest = rest.trim_start_matches([',', ' ']);
            if rest.starts_with("0x") && hex_run(&rest.chars().collect::<Vec<_>>(), 2) == 4 {
                push(Class::AddressForm, format!("0x{token}, 0x…"));
            }
            continue;
        }
        // A bare token needs a digit and a letter to be read as hex at all.
        if prefix.is_empty()
            && !(token.chars().any(|c| c.is_ascii_digit())
                && token.chars().any(char::is_alphabetic))
        {
            continue;
        }
        if known(lex, &token) {
            push(Class::AddressKnown, format!("{prefix}{token}"));
        }
    }
}

fn known(lex: &Lexicon, token: &str) -> bool {
    let up = token.to_uppercase();
    // Round values (X000) are the usual sub-pixel fractions and bit masks of a clean model; a
    // round address still trips the `$` and split forms.
    if up.len() == 4 && up.ends_with("000") {
        return false;
    }
    match up.len() {
        4 => {
            lex.has(&lex.addresses, &format!("w:{up}"))
                || lex.has(&lex.addresses, &format!("o:{up}"))
        }
        6 => {
            lex.has(&lex.addresses, &format!("r:{up}"))
                || (up.starts_with("7E")
                    && up
                        .get(2..)
                        .is_some_and(|w| lex.has(&lex.addresses, &format!("w:{w}"))))
        }
        _ => false,
    }
}

/// Check 2 over a whole text: one finding per phrase run, with its longest hit. A pair counts
/// only inside one compound identifier, and prose only for runs of three or four words
/// (`text::scan_ngrams`). An n-gram inside one compound identifier (`OpenTheDoor`) passes only
/// as an allowed phrase: a name built from player words is still the original's name.
fn names(lex: &Lexicon, allow: &Allow, src: &str, mut push: impl FnMut(usize, Class, String)) {
    let words = text::words(src);
    let mut covered_to = 0usize;
    let one_identifier = |start: usize, n: usize| {
        text::one_identifier(
            words
                .get(start..start.saturating_add(n))
                .unwrap_or_default(),
        )
    };
    let mut hits: Vec<(usize, usize, String)> = text::scan_ngrams(&words)
        .into_iter()
        .filter(|(start, n, g)| {
            lex.has(&lex.names, &format!("n:{g}")) && !allow.passes(g, one_identifier(*start, *n))
        })
        .collect();
    for (k, w) in words.iter().enumerate() {
        if lex.has(&lex.names, &format!("u:{}", w.stem)) && !allow.passes(&w.stem, false) {
            hits.push((k, 1, w.stem.clone()));
        }
    }
    hits.sort_by_key(|(start, n, _)| (*start, std::cmp::Reverse(*n)));
    for (start, n, gram) in hits {
        if start < covered_to {
            continue;
        }
        covered_to = start.saturating_add(n);
        let line = words.get(start).map_or(0, |w| w.line);
        push(line, Class::Name, gram);
    }
}

/// Check 3 on Rust: enums in a known code table's order, fields the decoder copies as is.
fn shapes(lex: &Lexicon, src: &str, mut push: impl FnMut(usize, Class, String)) {
    let toks = text::rust_tokens(src);
    let bare: Vec<Tok> = toks.iter().map(|(t, _)| t.clone()).collect();
    let mut i = 0usize;
    while let Some((t, line)) = toks.get(i) {
        let next = i.saturating_add(1);
        match (t, bare.get(next)) {
            (Tok::Ident(k), Some(Tok::Ident(name))) if k == "enum" => {
                let variants = lexicon::enum_variants(&bare, next);
                if let Some(detail) = enum_order(lex, &variants) {
                    push(*line, Class::EnumOrder, format!("{name}: {detail}"));
                }
            }
            (Tok::Ident(k), Some(Tok::Ident(name))) if k == "struct" => {
                for field in struct_fields(&bare, next) {
                    if lex.has(&lex.fields, &format!("f:{name}.{field}")) {
                        push(*line, Class::RamField, format!("{name}.{field}"));
                    }
                }
            }
            _ => {}
        }
        i = next;
    }
}

/// Whether `variants` follow one table: at least two (or every one of a two-variant enum)
/// named as the table's values, in rising code order; "value for value" when the implied
/// discriminants equal the codes.
fn enum_order(lex: &Lexicon, variants: &[(String, Option<u32>)]) -> Option<String> {
    let mut implied = 0u32;
    let named: Vec<(u64, u32)> = variants
        .iter()
        .map(|(v, explicit)| {
            let code = explicit.unwrap_or(implied);
            implied = code.saturating_add(1);
            (salted::hash(&lex.salt, &text::normalise(v)), code)
        })
        .collect();
    let mut best: Option<(usize, bool)> = None;
    for table in lex.codes.values() {
        let hits: Vec<(u32, u32)> = named
            .iter()
            .filter_map(|(h, own)| table.get(h).map(|code| (*code, *own)))
            .collect();
        let rising = hits.windows(2).all(|w| matches!(w, [a, b] if a.0 < b.0));
        let enough = hits.len() >= 3;
        if rising && enough && best.is_none_or(|(n, _)| hits.len() > n) {
            best = Some((hits.len(), hits.iter().all(|(code, own)| code == own)));
        }
    }
    best.map(|(n, exact)| {
        format!(
            "{n} of {} variants in a RAM code table's order{}",
            variants.len(),
            if exact { ", value for value" } else { "" }
        )
    })
}

fn struct_fields(toks: &[Tok], name_at: usize) -> Vec<String> {
    let mut i = name_at;
    while toks
        .get(i)
        .is_some_and(|t| !matches!(t, Tok::Punct('{' | ';' | '(')))
    {
        i = i.saturating_add(1);
    }
    if toks.get(i) != Some(&Tok::Punct('{')) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut depth = 0i32;
    while let Some(t) = toks.get(i) {
        match t {
            Tok::Punct('{' | '(' | '[' | '<') => depth = depth.saturating_add(1),
            Tok::Punct('}' | ')' | ']' | '>') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            Tok::Ident(field)
                if depth == 1 && toks.get(i.saturating_add(1)) == Some(&Tok::Punct(':')) =>
            {
                out.push(field.clone());
            }
            Tok::Ident(_) | Tok::Num(_) | Tok::Punct(_) | Tok::Str => {}
        }
        i = i.saturating_add(1);
    }
    out
}

/// Recognize only the absolute `::core::ptr::eq(...)` code spelling. This is a lexical
/// Name exception: library identity additionally requires the clean crate's mandatory
/// edition, manifest and extern-declaration gates; this scanner does not resolve bindings.
fn identity_names(src: &str) -> Cow<'_, str> {
    let tokens = text::rust_spans(src);
    let mut masked = None;
    for (start, path) in tokens.windows(10).enumerate() {
        let matches = matches!(
            path.iter().map(|t| &t.token).collect::<Vec<_>>().as_slice(),
            [Tok::Punct(':'), Tok::Punct(':'), Tok::Ident(core),
             Tok::Punct(':'), Tok::Punct(':'), Tok::Ident(ptr),
             Tok::Punct(':'), Tok::Punct(':'), Tok::Ident(eq), Tok::Punct('(')]
                if core == "core" && ptr == "ptr" && eq == "eq"
        );
        if !matches
            || ![0usize, 3, 6].into_iter().all(|i| {
                path.get(i)
                    .zip(path.get(i.saturating_add(1)))
                    .is_some_and(|(left, right)| left.end == right.start)
            })
        {
            continue;
        }
        // A preceding path segment, field, raw identifier or extra colon is not an
        // absolute root. Accept expression-start punctuation and the return keyword.
        if start
            .checked_sub(1)
            .and_then(|i| tokens.get(i))
            .is_some_and(|t| {
                !matches!(
                    t.token,
                    Tok::Punct(
                        '=' | '('
                            | '['
                            | '{'
                            | '}'
                            | ','
                            | ';'
                            | '!'
                            | '&'
                            | '|'
                            | '+'
                            | '-'
                            | '*'
                            | '/'
                            | '%'
                            | '^'
                    )
                ) && !matches!(&t.token, Tok::Ident(word) if word == "return")
            })
        {
            continue;
        }
        if let Some(ptr) = path.get(5) {
            let text = masked.get_or_insert_with(|| src.to_owned());
            text.replace_range(ptr.start..ptr.end, "   ");
        }
    }
    masked.map_or(Cow::Borrowed(src), Cow::Owned)
}

/// Rust's non-zero integers, which the name check would split into the words "non zero". One is
/// masked only where a `.rs` file's code writes it under its module, `num::NonZeroU16` (after
/// `use core::num;`, or within `core::num::NonZeroU16`), outside every macro: Rust's declaration
/// syntax can't take that spelling, but a macro's matcher can (`decl!(num::NonZeroU16)` declaring
/// `$n`), so a macro invocation's arguments and a `macro_rules!` body are never masked. A bare
/// `NonZeroU16`, a declaration, a comment, a string and any other file are always scanned. Every entry is a spelling the barrier no longer reads, so an addition needs
/// the same anchoring and a reviewer's sign-off.
const NUM_TYPES: &[&str] = &[
    "NonZeroU8",
    "NonZeroU16",
    "NonZeroU32",
    "NonZeroU64",
    "NonZeroU128",
    "NonZeroUsize",
    "NonZeroI8",
    "NonZeroI16",
    "NonZeroI32",
    "NonZeroI64",
    "NonZeroI128",
    "NonZeroIsize",
];

/// `src` with each of `NUM_TYPES` written as `num::` its name blanked; the `::` before it already
/// ends the phrase, so no words join across it.
fn library_names(src: &str) -> Cow<'_, str> {
    let tokens = text::rust_spans(src);
    let in_macro = macro_tokens(&tokens);
    let mut masked: Option<String> = None;
    for (at, path) in tokens.windows(4).enumerate() {
        let [module, first, second, name] = path else {
            continue;
        };
        if in_macro.get(at.saturating_add(3)).copied().unwrap_or(true) {
            continue;
        }
        let qualified = matches!(&module.token, Tok::Ident(word) if word == "num")
            && first.token == Tok::Punct(':')
            && second.token == Tok::Punct(':')
            && first.end == second.start;
        let Tok::Ident(word) = &name.token else {
            continue;
        };
        if !qualified || !NUM_TYPES.contains(&word.as_str()) {
            continue;
        }
        let text = masked.get_or_insert_with(|| src.to_owned());
        text.replace_range(
            name.start..name.end,
            &" ".repeat(name.end.saturating_sub(name.start)),
        );
    }
    masked.map_or(Cow::Borrowed(src), Cow::Owned)
}

/// Which tokens are inside a macro: a `name!` invocation's delimited arguments, or a
/// `macro_rules! name` definition's body.
fn macro_tokens(tokens: &[text::SpannedToken]) -> Vec<bool> {
    let mut inside = vec![false; tokens.len()];
    let mut at = 0usize;
    while at < tokens.len() {
        let bang = matches!(tokens.get(at).map(|t| &t.token), Some(Tok::Ident(_)))
            && tokens
                .get(at.saturating_add(1))
                .is_some_and(|t| t.token == Tok::Punct('!'));
        if !bang {
            at = at.saturating_add(1);
            continue;
        }
        // The delimiter after `!`, or after the name `macro_rules!` defines.
        let mut open = at.saturating_add(2);
        if matches!(tokens.get(open).map(|t| &t.token), Some(Tok::Ident(_))) {
            open = open.saturating_add(1);
        }
        let Some(Tok::Punct(opening @ ('(' | '[' | '{'))) = tokens.get(open).map(|t| &t.token)
        else {
            at = at.saturating_add(1);
            continue;
        };
        let closing = match opening {
            '(' => ')',
            '[' => ']',
            _ => '}',
        };
        let mut depth = 0usize;
        let mut end = open;
        while let Some(t) = tokens.get(end) {
            if t.token == Tok::Punct(*opening) {
                depth = depth.saturating_add(1);
            } else if t.token == Tok::Punct(closing) {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            end = end.saturating_add(1);
        }
        for flag in inside.iter_mut().take(end.saturating_add(1)).skip(at) {
            *flag = true;
        }
        at = end.saturating_add(1);
    }
    inside
}

/// Every check that applies to `path`'s contents.
pub fn file(lex: &Lexicon, allow: &Allow, path: &str, src: &str, out: &mut Vec<Finding>) {
    let mut push = |line: usize, class: Class, detail: String| {
        out.push(Finding {
            path: path.to_owned(),
            line,
            class,
            detail,
        });
    };
    for (n, line) in src.lines().enumerate() {
        addresses(lex, line, |class, detail| {
            push(n.saturating_add(1), class, detail);
        });
        for marker in routes(lex, &line.to_lowercase()) {
            push(n.saturating_add(1), Class::Route, marker);
        }
    }
    let rust = std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("rs"));
    let name_src = if rust {
        Cow::Owned(library_names(&identity_names(src)).into_owned())
    } else {
        Cow::Borrowed(src)
    };
    names(lex, allow, &name_src, &mut push);
    if rust {
        shapes(lex, src, &mut push);
    }
}

pub fn added(
    lex: &Lexicon,
    allow: &Allow,
    path: &str,
    start: Option<&str>,
    head: &str,
) -> Vec<Finding> {
    let mut before = Vec::new();
    if let Some(start) = start {
        file(lex, allow, path, start, &mut before);
    }
    let mut seen: BTreeMap<(Class, String), usize> = BTreeMap::new();
    for f in before {
        let count = seen.entry((f.class, f.detail)).or_default();
        *count = count.saturating_add(1);
    }
    let mut after = Vec::new();
    file(lex, allow, path, head, &mut after);
    after
        .into_iter()
        .filter(|f| match seen.get_mut(&(f.class, f.detail.clone())) {
            Some(count) if *count > 0 => {
                *count = count.saturating_sub(1);
                false
            }
            _ => true,
        })
        .collect()
}

/// The route markers, the lexicon's text that points an implementer at the original or the
/// observer's notes, that LOWER holds, each once, in the lexicon's order.
fn routes(lex: &Lexicon, lower: &str) -> Vec<String> {
    lex.routes
        .iter()
        .filter_map(|&(len, hash)| {
            (0..=lower.len().saturating_sub(len))
                .filter_map(|at| lower.get(at..at.saturating_add(len)))
                .find(|window| window.len() == len && salted::hash(&lex.salt, window) == hash)
                .map(str::to_owned)
        })
        .collect()
}

#[cfg(test)]
mod tests;
