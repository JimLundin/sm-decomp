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

const SCHEMA: &[u8] = b"sm-content/4 canonical/1";
const IMPORTER_REVISION: u32 = 6;
const BASE_SHA256: [u8; 32] = [
    0xe8, 0xb8, 0xfd, 0x1f, 0xd1, 0x67, 0xe9, 0x71, 0xcb, 0xa4, 0xa3, 0xf9, 0xaf, 0x98, 0x70, 0x40,
    0xf6, 0x43, 0xd1, 0xa8, 0x50, 0x23, 0xd2, 0xf8, 0x99, 0x7f, 0xd1, 0xf0, 0x5b, 0x14, 0xe3, 0x97,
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
        if self.magic != MAGIC {
            return Err(Fault::Format);
        }
        if self.key.rom != current.rom {
            return Err(Fault::Rom);
        }
        if self.key.schema != current.schema {
            return Err(Fault::Schema);
        }
        if self.key.importer == current.importer {
            Ok(())
        } else {
            Err(Fault::Importer)
        }
    }

    fn check_payload(&self) -> Result<(), Fault> {
        if <[u8; 32]>::from(Sha256::digest(&self.payload)) == BASE_SHA256 {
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

fn read(file: &Path, limit: u64) -> Result<Vec<u8>, Fault> {
    let failed = |error: std::io::Error| Fault::Read(error.kind());
    let mut options = std::fs::File::options();
    let _ = options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        let _ = options.custom_flags(libc::O_NONBLOCK);
    }
    let opened = options.open(file).map_err(failed)?;
    let metadata = opened.metadata().map_err(failed)?;
    if !metadata.is_file() {
        return Err(Fault::NotRegular);
    }
    if metadata.len() > limit {
        return Err(Fault::TooLarge);
    }
    let mut bytes = Vec::new();
    let read = opened
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if matches!(u64::try_from(read), Ok(size) if size <= limit) {
        Ok(bytes)
    } else {
        Err(Fault::TooLarge)
    }
}

#[cfg(test)]
mod tests;
