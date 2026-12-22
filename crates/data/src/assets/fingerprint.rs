use core::hash::Hasher;
use serde::{Deserialize, Serialize};

use crate::digest::Digest;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContentFingerprint(pub u64);

impl ContentFingerprint {
    pub fn of<T: Serialize + ?Sized>(content: &T) -> Result<Self, canonical::EncodeError> {
        let mut digest = Digest::default();
        digest.write(canonical::try_to_bytes(content)?.as_slice());
        Ok(Self(digest.finish()))
    }
}

#[cfg(test)]
mod tests;
