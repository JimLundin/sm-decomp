use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

mod cut_vectors;
mod indexed;
pub use indexed::Indexed;
mod non_empty;
pub use non_empty::NonEmpty;
pub mod spec;

const OVERRIDE: &str = "SM_VECTOR_FILE";

pub fn read(domain: &str) -> Result<String, String> {
    read_from(domain, env::var_os(OVERRIDE))
}

pub fn companion(domain: &str) -> Result<String, String> {
    read_from(domain, None)
}

fn read_from(domain: &str, chosen: Option<OsString>) -> Result<String, String> {
    if domain.contains('/') || domain.contains("..") {
        return Err(format!("{domain}: a domain holds no / or .."));
    }
    let path = path(chosen, domain);
    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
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

#[expect(
    clippy::missing_panics_doc,
    reason = "These test helpers fail the current vector test on an empty suite, mismatched case or unknown source"
)]
#[track_caller]
pub fn for_each_case<T>(cases: impl IntoIterator<Item = T>, mut check: impl FnMut(T)) -> usize {
    let mut count = 0usize;
    for case in cases {
        check(case);
        count = count.strict_add(1);
    }
    assert!(count != 0, "the file holds no cases");
    count
}

#[expect(
    clippy::missing_panics_doc,
    reason = "These test helpers fail the current vector test on an empty suite, mismatched case or unknown source"
)]
#[track_caller]
pub fn check_cases(cases: impl IntoIterator<Item = Result<(), String>>) -> usize {
    let mut failures = Vec::new();
    let count = for_each_case(cases, |result| {
        if let Err(error) = result {
            failures.push(error);
        }
    });
    assert!(
        failures.is_empty(),
        "{} of {count} cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
    count
}

pub fn case_result(id: &str, differences: &[String]) -> Result<(), String> {
    if differences.is_empty() {
        Ok(())
    } else {
        Err(format!("{id}:\n{}", differences.join("\n")))
    }
}

#[expect(
    clippy::missing_panics_doc,
    reason = "These test helpers fail the current vector test on an empty suite, mismatched case or unknown source"
)]
#[track_caller]
pub fn check_source(id: &str, source: &str) {
    assert!(
        ["constructed", "recorded"].contains(&source),
        "{id}: unknown source {source}"
    );
}

fn path(chosen: Option<OsString>, domain: &str) -> PathBuf {
    if let Some(path) = chosen {
        return PathBuf::from(path);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scenarios/vectors")
        .join(format!("{domain}.toml"))
}

#[cfg(test)]
mod tests;
