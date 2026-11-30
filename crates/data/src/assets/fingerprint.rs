use core::hash::Hasher;
use serde::{Deserialize, Serialize};

use crate::digest::Digest;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContentFingerprint(pub u64);

impl ContentFingerprint {
    #[must_use]
    pub fn of<T: serde::Serialize>(content: &T) -> Self {
        Self::of_bytes(&canonical::to_bytes(content))
    }

    #[must_use]
    pub fn of_bytes(bytes: &[u8]) -> Self {
        let mut digest = Digest::default();
        digest.write(bytes);
        Self(digest.finish())
    }
}

#[cfg(test)]
mod tests;
