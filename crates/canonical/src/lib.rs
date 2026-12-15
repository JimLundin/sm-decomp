use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

mod decode;
mod encode;

pub fn to_bytes<T: Serialize>(value: &T) -> Vec<u8> {
    try_to_bytes(value).unwrap_or_default()
}

pub fn try_to_bytes<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, EncodeError> {
    encode::to_bytes(value, encode::Format::Checkpoint).map_err(EncodeError)
}

pub fn try_identity_bytes<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, EncodeError> {
    encode::to_bytes(value, encode::Format::Identity).map_err(EncodeError)
}

pub fn from_bytes<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    decode::from_bytes(bytes)
}

#[derive(Debug)]
pub struct EncodeError(Error);

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for EncodeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    UnexpectedEnd,
    InvalidBool(u8),
    UnknownVariant { type_name: &'static str, tag: u8 },
    TrailingBytes(usize),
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

#[derive(Debug)]
enum Error {
    Decode(DecodeError),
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
