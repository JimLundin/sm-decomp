use std::path::{Path, PathBuf};

use canonical::CheckpointBytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::assets::{Content, InvalidContent};
use std::io::Read;

const BASE_SHA256: [u8; 32] = [
    0x4a, 0xbb, 0x37, 0x00, 0xb8, 0x7b, 0xd2, 0x4e, 0xae, 0x1e, 0x71, 0xe3, 0x7f, 0x89, 0x6d, 0x51,
    0xc7, 0x3c, 0x07, 0x03, 0xe2, 0xdc, 0x72, 0x64, 0x84, 0x23, 0xfe, 0xaa, 0xa2, 0x54, 0x55, 0xaa,
];
const BASE_LIMIT: u64 = 4 * 1024 * 1024;
const PACK_LIMIT: u64 = 64 * 1024;
const MAGIC: [u8; 8] = *b"SMCACHE1";

#[derive(Serialize, Deserialize)]
struct Envelope {
    magic: [u8; 8],
    payload: serde_bytes::ByteBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Directory,
    Read(std::io::ErrorKind),
    NotRegular,
    TooLarge,
    Encoding,
    Decode(canonical::DecodeError),
    Format,
    Fingerprint,
    Content(InvalidContent),
}

pub fn path() -> Result<PathBuf, Fault> {
    let dirs = directories::ProjectDirs::from("", "", "sm-decomp").ok_or(Fault::Directory)?;
    Ok(dirs.cache_dir().join(file_name(BASE_SHA256)))
}

fn file_name(digest: [u8; 32]) -> String {
    let prefix = digest
        .into_iter()
        .take(8)
        .fold(0_u64, |prefix, byte| (prefix << 8) | u64::from(byte));
    format!("{prefix:016x}.sm-content")
}

pub fn encode(assets: &Content) -> Result<CheckpointBytes, Fault> {
    let envelope = base(assets)?;
    canonical::try_to_bytes(&envelope).map_err(|_| Fault::Encoding)
}

pub fn verify_base(assets: &Content) -> Result<(), Fault> {
    let _ = base(assets)?;
    Ok(())
}

fn base(assets: &Content) -> Result<Envelope, Fault> {
    assets.validate().map_err(Fault::Content)?;
    let envelope = Envelope {
        magic: MAGIC,
        payload: canonical::try_to_bytes(assets)
            .map_err(|_| Fault::Encoding)?
            .into_vec()
            .into(),
    };
    envelope.check_payload()?;
    Ok(envelope)
}

impl Envelope {
    fn check_payload(&self) -> Result<(), Fault> {
        let digest: [u8; 32] = Sha256::digest(&self.payload).into();
        if digest == BASE_SHA256 {
            Ok(())
        } else {
            Err(Fault::Fingerprint)
        }
    }
}

pub fn decode(bytes: &CheckpointBytes) -> Result<Content, Fault> {
    let envelope: Envelope = canonical::from_bytes(bytes).map_err(Fault::Decode)?;
    if envelope.magic != MAGIC {
        return Err(Fault::Format);
    }
    envelope.check_payload()?;
    let assets: Content = canonical::from_raw_bytes(&envelope.payload).map_err(Fault::Decode)?;
    assets.validate().map_err(Fault::Content)?;
    Ok(assets)
}

pub fn load(file: &Path) -> Result<Content, Fault> {
    decode(&CheckpointBytes::from_raw(read(file, BASE_LIMIT)?))
}

pub fn load_look(file: &Path) -> Result<crate::assets::samus::looks::Pack, Fault> {
    canonical::from_raw_bytes(&read(file, PACK_LIMIT)?).map_err(Fault::Decode)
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
