use std::io::Read;
use std::path::{Path, PathBuf};

use canonical::CheckpointBytes;

pub const CARTRIDGE: data::cache::ContentDigest = data::cache::ContentDigest([
    0x04, 0x07, 0x5d, 0x3c, 0xbe, 0x35, 0xa5, 0x47, 0xd7, 0x04, 0x40, 0xf7, 0x03, 0xe2, 0xa9, 0xbb,
    0x01, 0x43, 0x6f, 0xcb, 0x61, 0x69, 0xf2, 0x13, 0x03, 0xd9, 0x52, 0x5a, 0x88, 0x5b, 0x0c, 0x22,
]);

const BASE_LIMIT: u64 = 4 * 1024 * 1024;
const PACK_LIMIT: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Directory,
    Read(std::io::ErrorKind),
    NotRegular,
    TooLarge,
}

pub fn path() -> Result<PathBuf, Fault> {
    let dirs = directories::ProjectDirs::from("", "", "sm-decomp").ok_or(Fault::Directory)?;
    Ok(dirs.cache_dir().join(CARTRIDGE.file_name()))
}

pub fn read_base(file: &Path) -> Result<CheckpointBytes, Fault> {
    read(file, BASE_LIMIT).map(CheckpointBytes::from_raw)
}

pub fn read_look(file: &Path) -> Result<Vec<u8>, Fault> {
    read(file, PACK_LIMIT)
}

#[cfg(unix)]
fn open_without_blocking(options: &mut std::fs::OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    let _ = options.custom_flags(libc::O_NONBLOCK);
}

#[cfg(not(unix))]
const fn open_without_blocking(_: &mut std::fs::OpenOptions) {}

fn read(file: &Path, limit: u64) -> Result<Vec<u8>, Fault> {
    let failed = |error: std::io::Error| Fault::Read(error.kind());
    let mut options = std::fs::File::options();
    let _ = options.read(true);
    open_without_blocking(&mut options);
    let opened = options.open(file).map_err(failed)?;
    let metadata = opened.metadata().map_err(failed)?;
    if metadata.is_file() {
        read_bounded(opened, metadata.len(), limit)
    } else {
        Err(Fault::NotRegular)
    }
}

fn read_bounded(opened: std::fs::File, length: u64, limit: u64) -> Result<Vec<u8>, Fault> {
    if length > limit {
        Err(Fault::TooLarge)
    } else {
        let bytes = std::io::BufReader::new(opened.take(limit.saturating_add(1)))
            .bytes()
            .collect::<Result<Vec<u8>, std::io::Error>>()
            .map_err(|error| Fault::Read(error.kind()))?;
        if matches!(u64::try_from(bytes.len()), Ok(size) if size <= limit) {
            Ok(bytes)
        } else {
            Err(Fault::TooLarge)
        }
    }
}

#[cfg(test)]
mod tests;
