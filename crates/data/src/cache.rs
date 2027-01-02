use canonical::CheckpointBytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::assets::{Content, InvalidContent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentDigest(pub [u8; 32]);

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

impl ContentDigest {
    #[must_use]
    pub fn of(payload: &[u8]) -> Self {
        Self(Sha256::digest(payload).into())
    }

    #[must_use]
    pub fn file_name(self) -> String {
        let prefix = self
            .0
            .into_iter()
            .take(8)
            .fold(0_u64, |prefix, byte| (prefix << 8) | u64::from(byte));
        format!("{prefix:016x}.sm-content")
    }
}

pub fn encode(expected: ContentDigest, assets: &Content) -> Result<CheckpointBytes, Fault> {
    let envelope = base(expected, assets)?;
    canonical::try_to_bytes(&envelope).map_err(|_| Fault::Encoding)
}

pub fn verify_base(expected: ContentDigest, assets: &Content) -> Result<(), Fault> {
    let _ = base(expected, assets)?;
    Ok(())
}

fn base(expected: ContentDigest, assets: &Content) -> Result<Envelope, Fault> {
    assets.validate().map_err(Fault::Content)?;
    let envelope = Envelope {
        magic: MAGIC,
        payload: canonical::try_to_bytes(assets)
            .map_err(|_| Fault::Encoding)?
            .into_vec()
            .into(),
    };
    envelope.check_payload(expected)?;
    Ok(envelope)
}

impl Envelope {
    fn check_payload(&self, expected: ContentDigest) -> Result<(), Fault> {
        if ContentDigest::of(&self.payload) == expected {
            Ok(())
        } else {
            Err(Fault::Fingerprint)
        }
    }
}

pub fn decode(expected: ContentDigest, bytes: &CheckpointBytes) -> Result<Content, Fault> {
    let envelope: Envelope = canonical::from_bytes(bytes).map_err(Fault::Decode)?;
    if envelope.magic != MAGIC {
        return Err(Fault::Format);
    }
    envelope.check_payload(expected)?;
    let assets: Content = canonical::from_raw_bytes(&envelope.payload).map_err(Fault::Decode)?;
    assets.validate().map_err(Fault::Content)?;
    Ok(assets)
}

pub fn decode_look(bytes: &[u8]) -> Result<crate::assets::samus::looks::Pack, Fault> {
    canonical::from_raw_bytes(bytes).map_err(Fault::Decode)
}

#[cfg(test)]
mod tests;
