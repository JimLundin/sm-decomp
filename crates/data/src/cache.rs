use canonical::CheckpointBytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::assets::{Content, InvalidContent};

const BASE_SHA256: [u8; 32] = [
    0x4a, 0xbb, 0x37, 0x00, 0xb8, 0x7b, 0xd2, 0x4e, 0xae, 0x1e, 0x71, 0xe3, 0x7f, 0x89, 0x6d, 0x51,
    0xc7, 0x3c, 0x07, 0x03, 0xe2, 0xdc, 0x72, 0x64, 0x84, 0x23, 0xfe, 0xaa, 0xa2, 0x54, 0x55, 0xaa,
];
const MAGIC: [u8; 8] = *b"SMCACHE1";

#[derive(Serialize, Deserialize)]
struct Envelope {
    magic: [u8; 8],
    payload: serde_bytes::ByteBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Encoding,
    Decode(canonical::DecodeError),
    Format,
    Fingerprint,
    Content(InvalidContent),
}

#[must_use]
pub fn name() -> String {
    file_name(BASE_SHA256)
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

pub fn decode_look(bytes: &[u8]) -> Result<crate::assets::samus::looks::Pack, Fault> {
    canonical::from_raw_bytes(bytes).map_err(Fault::Decode)
}

#[cfg(test)]
mod tests;
