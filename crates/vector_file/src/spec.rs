//! A behaviour spec's entries, read by a clean crate's spec test and held to its vectors.
//!
//! The spec is the catalogue: each `### <Id>` heading with a `- kind:` line is an entry, and its
//! `- summary:`, `- kind:`, `- switch:` and `- checked:` bullets are its fields (MODEL §5). A
//! `### ` heading with no `- kind:` line is a section. Lines in fenced code blocks don't count.

use std::collections::{BTreeMap, BTreeSet};

/// What kind of behaviour an entry is: its `kind:` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A deliberate game rule.
    Mechanic,
    /// Unintended behaviour the game has and the model reproduces.
    Quirk,
    /// When a rule acts: order within a frame, slowdown and loading time.
    Timing,
    /// Something a step reports for its caller to show or act on.
    Output,
    /// A quirk of an output's encoding.
    Encoding,
}

/// How an entry can be adjusted: its `switch:` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// `none`: always as the spec gives it.
    Fixed,
    /// A named rule of its own may stand in for it.
    Toggle,
    /// Its `params` come from `Rules`.
    Parameter,
}

/// How the spec checks an entry: its `checked:` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    /// By recorded or constructed vectors.
    ByVectors,
    /// On the original alone.
    OriginalOnly,
}

/// One spec entry: its heading and its catalogue bullets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The heading's id.
    pub id: String,
    /// The summary, its continued lines joined with single spaces.
    pub summary: String,
    /// Its kinds, in the order the line gives them; at least one.
    pub kinds: Vec<Kind>,
    /// Its switch.
    pub switch: Switch,
    /// How it is checked.
    pub checked: Checked,
}

/// Every entry of `spec`, in its order.
///
/// # Errors
///
/// The entry and its line, where an entry lacks a summary, kind, switch or checked line, gives a
/// word outside the schema, has an id that isn't `UpperCamelCase`, or repeats an id.
pub fn entries(spec: &str) -> Result<Vec<Entry>, String> {
    let mut errors = Vec::new();
    let mut found = Vec::new();
    let mut first_lines = BTreeMap::new();
    for block in blocks(spec) {
        let Some(kind) = block.field("kind") else {
            continue;
        };
        if let Some(first) = first_lines.insert(block.id, block.line) {
            errors.push(block.fault(&format!("repeats the entry at line {first}")));
        }
        match block.entry(kind) {
            Ok(entry) => found.push(entry),
            Err(fault) => errors.push(fault),
        }
    }
    joined(&errors).map(|()| found)
}

/// Holds `spec` to its vectors: every entry checked by vectors is among `cited`, and every name
/// in `cited` is an entry.
///
/// # Errors
///
/// What [`entries`] refuses, else each entry no vector cites and each cited name the spec lacks.
pub fn check(spec: &str, cited: &[impl AsRef<str>]) -> Result<(), String> {
    let entries = entries(spec)?;
    let cited: BTreeSet<&str> = cited.iter().map(AsRef::as_ref).collect();
    let ids: BTreeSet<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
    let uncited = entries
        .iter()
        .filter(|entry| entry.checked == Checked::ByVectors && !cited.contains(entry.id.as_str()))
        .map(|entry| format!("{}: checked by vectors, but no vector cites it", entry.id));
    let unknown = cited
        .difference(&ids)
        .map(|name| format!("{name}: a vector cites it, but the spec has no such entry"));
    joined(&uncited.chain(unknown).collect::<Vec<_>>())
}

/// The names in the `entries` of every table in `vectors`' arrays of tables, at any depth,
/// sorted and each once.
///
/// # Errors
///
/// Why `vectors` isn't TOML, or that an `entries` value isn't an array of strings.
pub fn cited(vectors: &str) -> Result<Vec<String>, String> {
    let file: toml::Value = toml::from_str(vectors).map_err(|e| e.to_string())?;
    let mut names = BTreeSet::new();
    cite(&file, &mut names)?;
    Ok(names.into_iter().collect())
}

fn cite(value: &toml::Value, names: &mut BTreeSet<String>) -> Result<(), String> {
    match value {
        toml::Value::Array(items) => items.iter().try_for_each(|item| {
            if let Some(entries) = item.get("entries") {
                names.extend(entry_names(entries)?);
            }
            cite(item, names)
        }),
        toml::Value::Table(table) => table
            .iter()
            .filter(|(key, _)| *key != "entries")
            .try_for_each(|(_, inner)| cite(inner, names)),
        toml::Value::String(_)
        | toml::Value::Integer(_)
        | toml::Value::Float(_)
        | toml::Value::Boolean(_)
        | toml::Value::Datetime(_) => Ok(()),
    }
}

fn entry_names(entries: &toml::Value) -> Result<Vec<String>, String> {
    let refused = || format!("entries = {entries}: not an array of strings");
    let toml::Value::Array(items) = entries else {
        return Err(refused());
    };
    items
        .iter()
        .map(|item| item.as_str().map(str::to_owned).ok_or_else(refused))
        .collect()
}

struct Block<'a> {
    id: &'a str,
    line: usize,
    bullets: Vec<Bullet<'a>>,
}

struct Bullet<'a> {
    field: &'a str,
    value: String,
    line: usize,
}

impl<'a> Block<'a> {
    fn field(&self, field: &str) -> Option<&Bullet<'a>> {
        self.bullets
            .iter()
            .find(|bullet| bullet.field.eq_ignore_ascii_case(field))
    }

    fn fault(&self, what: &str) -> String {
        format!("line {}: {}: {what}", self.line, self.id)
    }

    fn entry(&self, kind: &Bullet<'a>) -> Result<Entry, String> {
        if !is_upper_camel_case(self.id) {
            return Err(self.fault("the id isn't `UpperCamelCase`"));
        }
        let required = |field: &str| {
            self.field(field)
                .ok_or_else(|| self.fault(&format!("no `- {field}:` line")))
        };
        let summary = required("summary")?;
        let switch = required("switch")?;
        let checked = required("checked")?;
        Ok(Entry {
            id: self.id.to_owned(),
            summary: summary.value.clone(),
            kinds: self.read(kind, kinds)?,
            switch: self.read(switch, switch_of)?,
            checked: self.read(checked, checked_of)?,
        })
    }

    fn read<T>(&self, bullet: &Bullet<'_>, word: fn(&str) -> Option<T>) -> Result<T, String> {
        word(&plain(&bullet.value)).ok_or_else(|| {
            format!(
                "line {}: {}: `{}: {}` is outside the schema",
                bullet.line, self.id, bullet.field, bullet.value
            )
        })
    }
}

fn blocks(spec: &str) -> Vec<Block<'_>> {
    let mut blocks: Vec<Block<'_>> = Vec::new();
    let mut place = Place::Outside;
    let mut fenced = false;
    for (line, text) in (1..).zip(spec.lines()) {
        if text.trim_start().starts_with("```") {
            fenced = !fenced;
            place = place.closed();
            continue;
        }
        if fenced {
            continue;
        }
        let mut block = blocks.last_mut().filter(|_| place != Place::Outside);
        if let Some(id) = text.strip_prefix("### ") {
            blocks.push(Block {
                id: id.trim(),
                line,
                bullets: Vec::new(),
            });
            place = Place::Block;
        } else if text.starts_with('#') {
            place = Place::Outside;
        } else if let Some((field, value)) = bullet(text)
            && let Some(block) = block.as_deref_mut()
        {
            block.bullets.push(Bullet {
                field,
                value: value.to_owned(),
                line,
            });
            place = Place::Bullet;
        } else if let Some(open) = block.and_then(|block| block.bullets.last_mut())
            && place == Place::Bullet
            && text.starts_with("  ")
            && !text.trim().is_empty()
        {
            open.value.push(' ');
            open.value.push_str(text.trim());
        } else {
            place = place.closed();
        }
    }
    blocks
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Outside,
    Block,
    Bullet,
}

impl Place {
    const fn closed(self) -> Self {
        match self {
            Self::Outside => Self::Outside,
            Self::Block | Self::Bullet => Self::Block,
        }
    }
}

fn bullet(text: &str) -> Option<(&str, &str)> {
    let (field, value) = text.strip_prefix("- ")?.split_once(':')?;
    field
        .chars()
        .all(|c| c.is_ascii_alphabetic())
        .then_some((field, value.trim()))
}

fn is_upper_camel_case(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_uppercase())
        && id.chars().all(|c| c.is_ascii_alphanumeric())
}

fn plain(value: &str) -> String {
    let lower = value.replace("**", "").to_lowercase();
    let trimmed = lower.trim();
    trimmed
        .strip_suffix('.')
        .unwrap_or(trimmed)
        .trim_end()
        .to_owned()
}

fn kinds(line: &str) -> Option<Vec<Kind>> {
    let words: Vec<&str> = line
        .split(',')
        .flat_map(|part| part.split(" and "))
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return None;
    }
    words.into_iter().map(kind).collect()
}

fn kind(word: &str) -> Option<Kind> {
    match word {
        "mechanic" => Some(Kind::Mechanic),
        "quirk" => Some(Kind::Quirk),
        "timing" => Some(Kind::Timing),
        "output" => Some(Kind::Output),
        "encoding" => Some(Kind::Encoding),
        _ => None,
    }
}

fn switch_of(line: &str) -> Option<Switch> {
    let first = line.split_whitespace().next()?;
    match first.trim_end_matches(|c: char| !c.is_ascii_alphabetic()) {
        "none" | "fixed" => Some(Switch::Fixed),
        "toggle" => Some(Switch::Toggle),
        "parameter" => Some(Switch::Parameter),
        _ => None,
    }
}

fn checked_of(line: &str) -> Option<Checked> {
    if line.starts_with("oracle") || line.starts_with("constructed") {
        Some(Checked::ByVectors)
    } else if line.starts_with("original only") {
        Some(Checked::OriginalOnly)
    } else {
        None
    }
}

fn joined(errors: &[String]) -> Result<(), String> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[cfg(test)]
mod tests;
