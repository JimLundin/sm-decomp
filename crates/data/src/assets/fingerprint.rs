//! The content fingerprint (docs/architecture/assets.md §2, §6): the digest of a record set's
//! canonical encoding, by which a Checkpoint or a cache knows the content it was made with.

use core::hash::Hasher;

use canonical::{Canonical, to_bytes};

use crate::digest::Digest;

/// The digest of a record set's canonical encoding and of its shape.
///
/// Two sets with the same fingerprint hold the same records; a set whose format changed has
/// another one even where its bytes happen to agree, since the shape's schema is mixed in.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContentFingerprint(pub u64);

impl ContentFingerprint {
    /// The fingerprint of `content`.
    #[must_use]
    pub fn of<T: Canonical>(content: &T) -> Self {
        Self::of_encoding::<T>(&to_bytes(content))
    }

    /// The fingerprint of the content whose canonical encoding as a `T` is `encoding`.
    #[must_use]
    pub fn of_encoding<T: Canonical>(encoding: &[u8]) -> Self {
        let mut digest = Digest::default();
        digest.write_u64(T::SCHEMA);
        digest.write(encoding);
        Self(digest.finish())
    }
}

#[cfg(test)]
mod tests;
