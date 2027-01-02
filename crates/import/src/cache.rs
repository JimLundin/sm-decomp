use std::io::Write;
use std::path::Path;

use crate::{content, reader::Refused, rom::Rom};
use data::cache;

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    Import(Refused),
    Content(cache::Fault),
    Write(std::io::ErrorKind),
}

pub fn install(rom: &Rom, file: &Path) -> Result<(), Fault> {
    let assets = content(rom).map_err(Fault::Import)?.content;
    let bytes = cache::encode(content_cache::CARTRIDGE, &assets).map_err(Fault::Content)?;
    replace(file, bytes.as_slice()).map_err(|error| Fault::Write(error.kind()))
}

fn replace(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let directory = match file.parent() {
        Some(parent) if parent.as_os_str() != std::ffi::OsStr::new("") => parent,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(directory)?;
    let mut fresh = tempfile::NamedTempFile::new_in(directory)?;
    fresh.write_all(bytes)?;
    fresh.as_file().sync_all()?;
    let _ = fresh.persist(file)?;
    Ok(())
}

#[cfg(test)]
mod tests;
