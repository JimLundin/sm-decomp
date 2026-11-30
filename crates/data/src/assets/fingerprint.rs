//! The content fingerprint (docs/architecture/assets.md §2, §6): the digest of a record set's
//! bytes in the one codec, by which a Checkpoint or a cache knows the content it was made with.

use core::hash::Hasher;
use serde::{Deserialize, Serialize};

use crate::digest::Digest;

/// The digest of a record set's bytes alone.
///
/// Two sets with the same fingerprint hold the same records. Two types whose bytes agree share
/// a fingerprint, but they never meet: each caller digests one type, known where it's called.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContentFingerprint(pub u64);

impl ContentFingerprint {
    /// The fingerprint of `content`.
    #[must_use]
    pub fn of<T: serde::Serialize>(content: &T) -> Self {
        let mut digest = Digest::default();
        digest.write(&canonical::to_bytes(content));
        Self(digest.finish())
    }
}

#[cfg(test)]
mod tests;
