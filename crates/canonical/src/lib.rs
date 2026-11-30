//! The one codec of the State (K6): every State type, and every `data` type it holds, derives
//! serde's `Serialize` and `Deserialize`, and [`to_bytes`] and [`from_bytes`] write and read it
//! in one binary format. It is its own crate, not part of `game`, so `data`, `import` and
//! `verify` use it without depending on `game`. A Checkpoint is a State's bytes.
//!
//! The format is byte-exact and doesn't describe itself: a type's own serde code says what it
//! reads. Integers are fixed-width little-endian, a `bool` is one byte that must be 0 or 1, an
//! enum is a one-byte tag (declaration order) followed by its fields, an `Option` is a tag then
//! its value, a sequence or map is a `u32` length then its elements, and a struct, tuple or array
//! is its fields with no length. A `Box` is transparent.

use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

mod decode;
mod encode;

/// The bytes of `value`. A value serde can't write here, one whose own serde code refuses it or
/// that skips a field, is written as no bytes, which [`from_bytes`] refuses for any type that
/// holds data.
pub fn to_bytes<T: Serialize>(value: &T) -> Vec<u8> {
    encode::to_bytes(value).unwrap_or_default()
}

/// Decodes a whole value from `bytes`, which must hold nothing after it.
///
/// # Errors
/// Bytes that end inside a value, a bad bool or tag, bytes left over, or a refusing type.
pub fn from_bytes<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    decode::from_bytes(bytes)
}

/// Why bytes didn't decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The bytes ended inside a value.
    UnexpectedEnd,
    /// A `bool` byte other than 0 or 1.
    InvalidBool(u8),
    /// An enum or `Option` tag with no variant.
    UnknownVariant {
        /// The enum's name.
        type_name: &'static str,
        /// The tag read.
        tag: u8,
    },
    /// Bytes left over after a whole value.
    TrailingBytes(usize),
    /// Bytes the type's own serde code refused, or a form the format can't read.
    Refused,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd => write!(f, "the bytes end inside a value"),
            Self::InvalidBool(byte) => write!(f, "bool byte {byte:#04x} is neither 0 nor 1"),
            Self::UnknownVariant { type_name, tag } => {
                write!(f, "{type_name} has no variant {tag}")
            }
            Self::TrailingBytes(count) => write!(f, "{count} bytes after the value"),
            Self::Refused => write!(f, "the type refused the bytes"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Why serde couldn't write or read a value: the format's own fault, or the type's.
#[derive(Debug)]
enum Error {
    /// The bytes don't hold a value.
    Decode(DecodeError),
    /// The type's own serde code, or a form the format doesn't take, refused it.
    Custom(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decode(error) => error.fmt(f),
            Self::Custom(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl serde::ser::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self::Custom(message.to_string())
    }
}

impl serde::de::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self::Custom(message.to_string())
    }
}

impl From<DecodeError> for Error {
    fn from(error: DecodeError) -> Self {
        Self::Decode(error)
    }
}
