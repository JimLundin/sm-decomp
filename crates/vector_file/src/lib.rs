use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

mod cut_vectors;
mod indexed;
pub use indexed::{Indexed, IndexedEntry};
mod non_empty;
pub use non_empty::NonEmpty;
pub mod spec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListFault {
    Empty,
    DuplicateIndex,
}

impl std::fmt::Display for ListFault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::Empty => "expected at least one entry",
            Self::DuplicateIndex => "duplicate index",
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EmptyTable;

impl<'de> serde::Deserialize<'de> for EmptyTable {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_map(Self)
    }
}

impl<'de> serde::de::Visitor<'de> for EmptyTable {
    type Value = Self;

    fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("an empty table")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut table: A) -> Result<Self, A::Error> {
        match table.next_key::<serde::de::IgnoredAny>()? {
            None => Ok(Self),
            Some(_) => Err(serde::de::Error::custom("expected an empty table")),
        }
    }
}

const OVERRIDE: &str = "SM_VECTOR_FILE";

pub fn read(domain: &str) -> Result<String, String> {
    read_from(domain, env::var_os(OVERRIDE))
}

pub fn companion(domain: &str) -> Result<String, String> {
    read_from(domain, None)
}

fn read_from(domain: &str, chosen: Option<OsString>) -> Result<String, String> {
    if domain.contains('/') || domain.contains("..") {
        Err(format!("{domain}: a domain holds no / or .."))
    } else {
        let path = path(chosen, domain);
        fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

pub fn load<T: DeserializeOwned>(domain: &str) -> Result<T, String> {
    let text = read(domain)?;
    toml::from_str(&text).map_err(|error| format!("{domain}: {error}"))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorList<T> {
    vector: NonEmpty<T>,
}

pub fn load_vectors<T: DeserializeOwned>(domain: &str) -> Result<NonEmpty<T>, String> {
    let file: VectorList<T> = load(domain)?;
    Ok(file.vector)
}

pub fn for_each_case<T>(
    cases: impl IntoIterator<Item = T>,
    mut check: impl FnMut(T),
) -> Result<usize, String> {
    let count = cases
        .into_iter()
        .map(&mut check)
        .fold(0usize, |count, ()| count.strict_add(1));
    if count == 0 {
        Err("the file holds no cases".into())
    } else {
        Ok(count)
    }
}

pub fn check_cases(cases: impl IntoIterator<Item = Result<(), String>>) -> Result<usize, String> {
    let results = NonEmpty::try_from(cases.into_iter().collect::<Vec<Result<(), String>>>())
        .map_err(|_| String::from("the file holds no cases"))?;
    let count = results.len();
    let failures: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    if failures.is_empty() {
        Ok(count)
    } else {
        Err(format!(
            "{} of {count} cases failed:\n{}",
            failures.len(),
            failures.join("\n")
        ))
    }
}

pub fn case_result(id: &str, differences: &[String]) -> Result<(), String> {
    if differences.is_empty() {
        Ok(())
    } else {
        Err(format!("{id}:\n{}", differences.join("\n")))
    }
}

pub fn check_source(id: &str, source: &str) -> Result<(), String> {
    match source {
        "constructed" | "recorded" => Ok(()),
        _ => Err(format!("{id}: unknown source {source}")),
    }
}

fn path(chosen: Option<OsString>, domain: &str) -> PathBuf {
    match chosen {
        Some(path) => PathBuf::from(path),
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scenarios/vectors")
            .join(format!("{domain}.toml")),
    }
}

#[cfg(test)]
mod tests;
