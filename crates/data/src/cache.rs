use std::path::{Path, PathBuf};

use canonical::CheckpointBytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::assets::{Content, InvalidContent, fingerprint::ContentFingerprint};
use std::io::Read;

pub const ROM_SHA256: [u8; 32] = [
    0x12, 0xb7, 0x7c, 0x4b, 0xc9, 0xc1, 0x83, 0x2c, 0xee, 0x88, 0x81, 0x24, 0x46, 0x59, 0x06, 0x5e,
    0xe1, 0xd8, 0x4c, 0x70, 0xc3, 0xd2, 0x9e, 0x6e, 0xaf, 0x92, 0xe6, 0x79, 0x8c, 0xc2, 0xca, 0x72,
];

const SCHEMA: &[u8] = b"sm-content/6 canonical/1";
const IMPORTER_REVISION: u32 = 8;
const BASE_SHA256: [u8; 32] = [
    0x4a, 0xbb, 0x37, 0x00, 0xb8, 0x7b, 0xd2, 0x4e, 0xae, 0x1e, 0x71, 0xe3, 0x7f, 0x89, 0x6d, 0x51,
    0xc7, 0x3c, 0x07, 0x03, 0xe2, 0xdc, 0x72, 0x64, 0x84, 0x23, 0xfe, 0xaa, 0xa2, 0x54, 0x55, 0xaa,
];
const BASE_LIMIT: u64 = 4 * 1024 * 1024;
const PACK_LIMIT: u64 = 64 * 1024;
const MAGIC: [u8; 8] = *b"SMCACHE1";

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
struct Key {
    rom: [u8; 32],
    schema: [u8; 32],
    importer: u32,
}

impl Key {
    fn current() -> Self {
        Self {
            rom: ROM_SHA256,
            schema: Sha256::digest(SCHEMA).into(),
            importer: IMPORTER_REVISION,
        }
    }

    fn check_rom(&self, current: &Self) -> Result<(), Fault> {
        if self.rom == current.rom {
            self.check_schema(current)
        } else {
            Err(Fault::Rom)
        }
    }

    fn check_schema(&self, current: &Self) -> Result<(), Fault> {
        if self.schema == current.schema {
            self.check_importer(current)
        } else {
            Err(Fault::Schema)
        }
    }

    const fn check_importer(&self, current: &Self) -> Result<(), Fault> {
        if self.importer == current.importer {
            Ok(())
        } else {
            Err(Fault::Importer)
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    magic: [u8; 8],
    key: Key,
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
    Rom,
    Schema,
    Importer,
    Fingerprint,
    Content(InvalidContent),
}

pub fn path() -> Result<PathBuf, Fault> {
    let dirs = directories::ProjectDirs::from("", "", "sm-decomp").ok_or(Fault::Directory)?;
    let key = ContentFingerprint::of(&Key::current()).map_err(|_| Fault::Encoding)?;
    Ok(dirs.cache_dir().join(format!("{:016x}.sm-content", key.0)))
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
        key: Key::current(),
        payload: canonical::try_to_bytes(assets)
            .map_err(|_| Fault::Encoding)?
            .into_vec()
            .into(),
    };
    envelope.check_payload()?;
    Ok(envelope)
}

impl Envelope {
    fn check_header(&self) -> Result<(), Fault> {
        let current = Key::current();
        if self.magic == MAGIC {
            self.key.check_rom(&current)
        } else {
            Err(Fault::Format)
        }
    }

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
    envelope.check_header()?;
    let fingerprint = envelope.check_payload();
    let assets: Content =
        canonical::from_raw_bytes(&envelope.payload).map_err(|error| match fingerprint {
            Ok(()) => Fault::Decode(error),
            Err(fault) => fault,
        })?;
    assets.validate().map_err(Fault::Content)?;
    fingerprint?;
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
