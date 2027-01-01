use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

mod decode;
mod encode;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointBytes(Vec<u8>);

impl CheckpointBytes {
    #[must_use]
    pub const fn from_raw(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn as_slice(&self) -> &[u8] {
        self.0.as_slice()
    }

    #[must_use]
    pub fn into_vec(self) -> Vec<u8> {
        self.0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct IdentityBytes(Vec<u8>);

impl IdentityBytes {
    #[must_use]
    pub const fn as_slice(&self) -> &[u8] {
        self.0.as_slice()
    }
}

pub fn try_to_bytes<T: Serialize + ?Sized>(value: &T) -> Result<CheckpointBytes, EncodeError> {
    encode::to_bytes(value, encode::Format::Checkpoint)
        .map(CheckpointBytes)
        .map_err(|cause| EncodeError { cause })
}

pub fn try_identity_bytes<T: Serialize + ?Sized>(value: &T) -> Result<IdentityBytes, EncodeError> {
    encode::to_bytes(value, encode::Format::Identity)
        .map(IdentityBytes)
        .map_err(|cause| EncodeError { cause })
}

pub fn from_bytes<T: DeserializeOwned + Serialize>(
    bytes: &CheckpointBytes,
) -> Result<T, DecodeError> {
    from_raw_bytes(bytes.as_slice())
}

pub fn from_raw_bytes<T: DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<T, DecodeError> {
    let value = decode::from_bytes(bytes)?;
    match try_to_bytes(&value) {
        Ok(encoded) if encoded.as_slice() == bytes => Ok(value),
        _ => Err(DecodeError::NonCanonical {
            type_name: std::any::type_name::<T>(),
        }),
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{cause}")]
pub struct EncodeError {
    cause: Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("the bytes end inside a value")]
    UnexpectedEnd,
    #[error("canonical encoding does not support Boolean values")]
    BooleanUnsupported,
    #[error("{type_name} has no variant {tag}")]
    UnknownVariant { type_name: &'static str, tag: u8 },
    #[error("{0} bytes after the value")]
    TrailingBytes(usize),
    #[error("the bytes are not the canonical encoding of {type_name}")]
    NonCanonical { type_name: &'static str },
    #[error("the type refused the bytes")]
    Refused,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("{0}")]
    Decode(#[from] DecodeError),
    #[error("{0}")]
    Custom(String),
}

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
