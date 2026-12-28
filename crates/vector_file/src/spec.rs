use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub use crate::cut_vectors::parse as cut_vectors;

use serde::Deserializer;
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mechanic,
    Quirk,
    Timing,
    Output,
    Encoding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Fixed,
    Toggle,
    Parameter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    ByVectors,
    OriginalOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub summary: String,
    pub kinds: Vec<Kind>,
    pub switch: Switch,
    pub checked: Checked,
}

impl Entry {
    fn is_uncited(&self, cited: &BTreeSet<&str>) -> bool {
        self.checked == Checked::ByVectors && !cited.contains(self.id.as_str())
    }
}

pub fn entries(spec: &str) -> Result<Vec<Entry>, String> {
    let outcomes: Vec<Result<Entry, String>> = blocks(spec)
        .iter()
        .scan(BTreeMap::new(), |lines, block| Some(block.outcomes(lines)))
        .flatten()
        .flatten()
        .collect();
    let errors: Vec<String> = outcomes
        .iter()
        .filter_map(|outcome| outcome.as_ref().err().cloned())
        .collect();
    joined(&errors).map(|()| outcomes.into_iter().flatten().collect())
}

pub fn check(spec: &str, cited: &[impl AsRef<str>]) -> Result<(), String> {
    let entries = entries(spec)?;
    let cited_names: BTreeSet<&str> = cited.iter().map(AsRef::as_ref).collect();
    let ids: BTreeSet<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
    let uncited = entries
        .iter()
        .filter(|entry| entry.is_uncited(&cited_names))
        .map(|entry| format!("{}: checked by vectors, but no vector cites it", entry.id));
    let unknown = cited_names
        .difference(&ids)
        .map(|name| format!("{name}: a vector cites it, but the spec has no such entry"));
    joined(&uncited.chain(unknown).collect::<Vec<String>>())
}

pub fn cited(vectors: &str) -> Result<Vec<String>, String> {
    let mut names = BTreeSet::new();
    Citations {
        names: &mut names,
        place: CitationPlace::Value,
    }
    .deserialize(toml::Deserializer::parse(vectors).map_err(|e| e.to_string())?)
    .map_err(|e| e.to_string())?;
    Ok(names.into_iter().collect())
}

struct Citations<'n> {
    names: &'n mut BTreeSet<String>,
    place: CitationPlace,
}

#[derive(Clone, Copy)]
enum CitationPlace {
    Value,
    ArrayItem,
    OutsideCitations,
}

impl CitationPlace {
    const fn item(self) -> Self {
        match self {
            Self::Value | Self::ArrayItem => Self::ArrayItem,
            Self::OutsideCitations => Self::OutsideCitations,
        }
    }
}

enum CitationField {
    Entries,
    Nested(CitationPlace),
}

impl CitationPlace {
    fn field(self, key: &str) -> CitationField {
        match (self, key) {
            (Self::ArrayItem, "entries") => CitationField::Entries,
            (Self::Value, "entries") | (Self::OutsideCitations, _) => {
                CitationField::Nested(Self::OutsideCitations)
            }
            _ => CitationField::Nested(Self::Value),
        }
    }
}

impl<'de> DeserializeSeed<'de> for Citations<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Citations<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a vector file")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<(), A::Error> {
        while items
            .next_element_seed(Citations {
                names: self.names,
                place: self.place.item(),
            })?
            .is_some()
        {}
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut table: A) -> Result<(), A::Error> {
        while let Some(key) = table.next_key::<String>()? {
            match self.place.field(&key) {
                CitationField::Entries => self.names.extend(table.next_value::<Vec<String>>()?),
                CitationField::Nested(place) => table.next_value_seed(Citations {
                    names: self.names,
                    place,
                })?,
            }
        }
        Ok(())
    }

    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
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

    fn outcomes(
        &self,
        first_lines: &mut BTreeMap<String, usize>,
    ) -> Option<Vec<Result<Entry, String>>> {
        self.field("kind")
            .map(|kind| self.kinded_outcomes(kind, first_lines))
    }

    fn kinded_outcomes(
        &self,
        kind: &Bullet<'_>,
        first_lines: &mut BTreeMap<String, usize>,
    ) -> Vec<Result<Entry, String>> {
        first_lines
            .insert(self.id.to_owned(), self.line)
            .map(|first| Err(self.fault(&format!("repeats the entry at line {first}"))))
            .into_iter()
            .chain([self.entry(kind)])
            .collect()
    }

    fn pascal_id(&self) -> Result<(), String> {
        if is_pascal_case(self.id) {
            Ok(())
        } else {
            Err(self.fault("the id isn't `UpperCamelCase`"))
        }
    }

    fn entry(&self, kind: &Bullet<'_>) -> Result<Entry, String> {
        self.pascal_id()?;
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

    fn read<T>(
        &self,
        bullet: &Bullet<'_>,
        word: impl FnOnce(&str) -> Option<T>,
    ) -> Result<T, String> {
        word(&plain(&bullet.value)).ok_or_else(|| self.outside_schema(bullet))
    }

    fn outside_schema(&self, bullet: &Bullet<'_>) -> String {
        format!(
            "line {}: {}: `{}: {}` is outside the schema",
            bullet.line, self.id, bullet.field, bullet.value
        )
    }
}

fn blocks(spec: &str) -> Vec<Block<'_>> {
    let mut blocks: Vec<Block<'_>> = Vec::new();
    let advance = |place, (index, text)| {
        let line = usize::strict_add(index, 1);
        let transition = Place::code_transition(place, text);
        let None = transition else {
            return transition.unwrap_or(place);
        };
        let mut block = blocks.last_mut().filter(|_| place != Place::Outside);
        if let Some(id) = text.strip_prefix("### ") {
            blocks.push(Block {
                id: id.trim(),
                line,
                bullets: Vec::new(),
            });
            Place::Block
        } else if text.starts_with('#') {
            Place::Outside
        } else if let Some(current) = block.as_deref_mut()
            && let Some(parsed) = bullet(line, text)
        {
            current.bullets.push(parsed);
            Place::Bullet
        } else if let Some(open) = block.and_then(|current| current.bullets.last_mut())
            && place == Place::Bullet
            && text.starts_with("  ")
            && !text.trim().is_empty()
        {
            open.value.push(' ');
            open.value.push_str(text.trim());
            place
        } else {
            place.closed()
        }
    };
    let _ = spec.lines().enumerate().fold(Place::Outside, advance);
    blocks
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Outside,
    Block,
    Bullet,
    CodeOutside,
    CodeInBlock,
}

impl Place {
    fn code_transition(self, text: &str) -> Option<Self> {
        if text.trim_start().starts_with("```") {
            Some(self.crossed())
        } else {
            match self {
                Self::CodeOutside | Self::CodeInBlock => Some(self),
                Self::Outside | Self::Block | Self::Bullet => None,
            }
        }
    }

    const fn crossed(self) -> Self {
        match self {
            Self::Outside => Self::CodeOutside,
            Self::Block | Self::Bullet => Self::CodeInBlock,
            Self::CodeOutside => Self::Outside,
            Self::CodeInBlock => Self::Block,
        }
    }

    const fn closed(self) -> Self {
        match self {
            Self::Bullet => Self::Block,
            Self::Outside | Self::Block | Self::CodeOutside | Self::CodeInBlock => self,
        }
    }
}

fn bullet(line: usize, text: &str) -> Option<Bullet<'_>> {
    let (field, value) = text.strip_prefix("- ")?.split_once(':')?;
    if field.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(Bullet {
            field,
            value: value.trim().to_owned(),
            line,
        })
    } else {
        None
    }
}

fn is_pascal_case(id: &str) -> bool {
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
    let kinds: Vec<Kind> = line
        .split(',')
        .flat_map(|part| part.split(" and "))
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(kind)
        .collect::<Option<Vec<Kind>>>()?;
    if kinds.is_empty() { None } else { Some(kinds) }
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
