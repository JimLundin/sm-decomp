use serde::ser::{self, Serialize};

use crate::Error;

#[derive(Clone, Copy)]
pub(crate) enum Format {
    Checkpoint,
    Identity,
}

impl Format {
    const fn length_width(self) -> usize {
        match self {
            Self::Checkpoint => 4,
            Self::Identity => 8,
        }
    }

    fn length(self, len: usize) -> Result<[u8; 8], Error> {
        let len = match self {
            Self::Checkpoint => u64::from(u32::try_from(len).map_err(|_| length_overflow())?),
            Self::Identity => u64::try_from(len).map_err(|_| length_overflow())?,
        };
        Ok(len.to_le_bytes())
    }
}

pub(crate) fn to_bytes<T: Serialize + ?Sized>(value: &T, format: Format) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    value.serialize(&mut Encoder {
        out: &mut out,
        format,
    })?;
    Ok(out)
}

fn length_overflow() -> Error {
    Error::Custom(String::from("the length exceeds the encoding format"))
}

struct Encoder<'o> {
    out: &'o mut Vec<u8>,
    format: Format,
}

impl Encoder<'_> {
    fn tag(&mut self, index: u32) -> Result<(), Error> {
        match self.format {
            Format::Checkpoint => self.out.push(u8::try_from(index).map_err(|_| {
                Error::Custom(format!("variant index {index} exceeds the checkpoint tag"))
            })?),
            Format::Identity => self.out.extend_from_slice(&index.to_le_bytes()),
        }
        Ok(())
    }
}

struct Counted<'e, 'o> {
    encoder: &'e mut Encoder<'o>,
    at: usize,
    count: usize,
}

impl<'e, 'o> Counted<'e, 'o> {
    fn start(encoder: &'e mut Encoder<'o>, len: Option<usize>) -> Result<Self, Error> {
        if let Some(len) = len {
            encoder.format.length(len)?;
        }
        let at = encoder.out.len();
        let end = at
            .checked_add(encoder.format.length_width())
            .ok_or_else(length_overflow)?;
        encoder.out.resize(end, 0);
        Ok(Self {
            encoder,
            at,
            count: 0,
        })
    }

    fn element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.count = self.count.checked_add(1).ok_or_else(length_overflow)?;
        value.serialize(&mut *self.encoder)
    }

    fn end(self) -> Result<(), Error> {
        let format = self.encoder.format;
        let len = format.length(self.count)?;
        let (len, _) = len
            .split_at_checked(format.length_width())
            .ok_or_else(length_overflow)?;
        let end = self.at.checked_add(len.len()).ok_or_else(length_overflow)?;
        let slot = self
            .encoder
            .out
            .get_mut(self.at..end)
            .ok_or_else(|| Error::Custom(String::from("a length's place is gone")))?;
        slot.copy_from_slice(len);
        Ok(())
    }
}

macro_rules! encode_le {
    ($($method:ident: $ty:ty),* $(,)?) => {$(
        fn $method(self, value: $ty) -> Result<(), Error> {
            self.out.extend_from_slice(&value.to_le_bytes());
            Ok(())
        }
    )*};
}

impl<'e, 'o> ser::Serializer for &'e mut Encoder<'o> {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Counted<'e, 'o>;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Counted<'e, 'o>;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    encode_le!(
        serialize_i8: i8, serialize_i16: i16, serialize_i32: i32, serialize_i64: i64,
        serialize_i128: i128, serialize_u8: u8, serialize_u16: u16, serialize_u32: u32,
        serialize_u64: u64, serialize_u128: u128,
    );

    fn serialize_bool(self, _value: bool) -> Result<(), Error> {
        Err(Error::Custom(String::from(
            "canonical encoding does not support Boolean values",
        )))
    }

    fn serialize_f32(self, value: f32) -> Result<(), Error> {
        self.serialize_u32(value.to_bits())
    }

    fn serialize_f64(self, value: f64) -> Result<(), Error> {
        self.serialize_u64(value.to_bits())
    }

    fn serialize_char(self, value: char) -> Result<(), Error> {
        self.serialize_u32(u32::from(value))
    }

    fn serialize_str(self, value: &str) -> Result<(), Error> {
        self.serialize_bytes(value.as_bytes())
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<(), Error> {
        let len = self.format.length(value.len())?;
        let (len, _) = len
            .split_at_checked(self.format.length_width())
            .ok_or_else(length_overflow)?;
        self.out.extend_from_slice(len);
        self.out.extend_from_slice(value);
        Ok(())
    }

    fn serialize_none(self) -> Result<(), Error> {
        self.out.push(0);
        Ok(())
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Error> {
        self.out.push(1);
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), Error> {
        Ok(())
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<(), Error> {
        Ok(())
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        index: u32,
        _variant: &'static str,
    ) -> Result<(), Error> {
        self.tag(index)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        index: u32,
        _variant: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        self.tag(index)?;
        value.serialize(self)
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Counted<'e, 'o>, Error> {
        Counted::start(self, len)
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self, Error> {
        Ok(self)
    }

    fn serialize_tuple_struct(self, _name: &'static str, _len: usize) -> Result<Self, Error> {
        Ok(self)
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self, Error> {
        self.tag(index)?;
        Ok(self)
    }

    fn serialize_map(self, len: Option<usize>) -> Result<Counted<'e, 'o>, Error> {
        Counted::start(self, len)
    }

    fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Self, Error> {
        Ok(self)
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self, Error> {
        self.tag(index)?;
        Ok(self)
    }

    fn is_human_readable(&self) -> bool {
        false
    }
}

impl ser::SerializeSeq for Counted<'_, '_> {
    type Ok = ();
    type Error = Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.element(value)
    }

    fn end(self) -> Result<(), Error> {
        Counted::end(self)
    }
}

impl ser::SerializeMap for Counted<'_, '_> {
    type Ok = ();
    type Error = Error;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
        self.element(key)
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        value.serialize(&mut *self.encoder)
    }

    fn end(self) -> Result<(), Error> {
        Counted::end(self)
    }
}

impl ser::SerializeTuple for &mut Encoder<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl ser::SerializeTupleStruct for &mut Encoder<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl ser::SerializeTupleVariant for &mut Encoder<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        value.serialize(&mut **self)
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

fn skipped(key: &'static str) -> Error {
    Error::Custom(format!(
        "field {key} is skipped, which the format can't place"
    ))
}

impl ser::SerializeStruct for &mut Encoder<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        _key: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        value.serialize(&mut **self)
    }

    fn skip_field(&mut self, key: &'static str) -> Result<(), Error> {
        Err(skipped(key))
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl ser::SerializeStructVariant for &mut Encoder<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        _key: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        value.serialize(&mut **self)
    }

    fn skip_field(&mut self, key: &'static str) -> Result<(), Error> {
        Err(skipped(key))
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::{Counted, Encoder, Format};

    #[test]
    fn counted_identity_length_keeps_bits_above_u32() {
        let mut bytes = Vec::new();
        let mut encoder = Encoder {
            out: &mut bytes,
            format: Format::Identity,
        };
        let mut counted = Counted::start(&mut encoder, None).unwrap();
        counted.count = 0x1_0000_0000;
        assert!(counted.end().is_ok());
        assert_eq!(bytes, [0, 0, 0, 0, 1, 0, 0, 0]);
    }

    #[test]
    fn counted_checkpoint_refuses_a_length_above_u32() {
        let mut bytes = Vec::new();
        let mut encoder = Encoder {
            out: &mut bytes,
            format: Format::Checkpoint,
        };
        let mut counted = Counted::start(&mut encoder, None).unwrap();
        counted.count = 0x1_0000_0000;
        assert!(counted.end().is_err());
    }
}
