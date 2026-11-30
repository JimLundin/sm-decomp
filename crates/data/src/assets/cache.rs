use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::fingerprint::ContentFingerprint;

pub const VANILLA_SHA256: [u8; 32] = [
    0x12, 0xb7, 0x7c, 0x4b, 0xc9, 0xc1, 0x83, 0x2c, 0xee, 0x88, 0x81, 0x24, 0x46, 0x59, 0x06, 0x5e,
    0xe1, 0xd8, 0x4c, 0x70, 0xc3, 0xd2, 0x9e, 0x6e, 0xaf, 0x92, 0xe6, 0x79, 0x8c, 0xc2, 0xca, 0x72,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Key {
    rom: [u8; 32],
    format: u16,
    importer: u16,
}

const KEY: Key = Key {
    rom: VANILLA_SHA256,
    format: 1,
    importer: 1,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Encoding,
    Decode(canonical::DecodeError),
    Key,
    Fingerprint,
}

#[must_use]
pub fn filename() -> String {
    format!("vanilla-{:016x}.sm-content", ContentFingerprint::of(&KEY).0)
}

pub fn encode<T: Serialize>(content: &T) -> Result<Vec<u8>, Fault> {
    let payload = canonical::to_bytes(content);
    if payload.is_empty() {
        return Err(Fault::Encoding);
    }
    let bytes = canonical::to_bytes(&(KEY, ContentFingerprint::of_bytes(&payload), payload));
    if bytes.is_empty() {
        return Err(Fault::Encoding);
    }
    Ok(bytes)
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Fault> {
    let (key, fingerprint, payload): (Key, ContentFingerprint, Vec<u8>) =
        canonical::from_bytes(bytes).map_err(Fault::Decode)?;
    if key != KEY {
        return Err(Fault::Key);
    }
    if ContentFingerprint::of_bytes(&payload) != fingerprint {
        return Err(Fault::Fingerprint);
    }
    canonical::from_bytes(&payload).map_err(Fault::Decode)
}

#[cfg(test)]
mod tests;
