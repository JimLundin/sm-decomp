use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

pub mod spec;

const OVERRIDE: &str = "SM_VECTOR_FILE";

pub fn read(domain: &str) -> Result<String, String> {
    if domain.contains('/') || domain.contains("..") {
        return Err(format!("{domain}: a domain holds no / or .."));
    }
    let path = path(env::var_os(OVERRIDE), domain);
    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

fn path(chosen: Option<OsString>, domain: &str) -> PathBuf {
    match chosen {
        Some(file) => PathBuf::from(file),
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scenarios/vectors")
            .join(format!("{domain}.toml")),
    }
}

#[cfg(test)]
mod tests;
