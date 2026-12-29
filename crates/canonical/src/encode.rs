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

    fn length(self, len: usize) -> Result<Length, Error> {
        match self {
            Self::Checkpoint => u32::try_from(len)
                .map(|size| Length::Checkpoint(size.to_le_bytes()))
                .map_err(|_| length_overflow()),
            Self::Identity => u64::try_from(len)
                .map(|size| Length::Identity(size.to_le_bytes()))
                .map_err(|_| length_overflow()),
        }
    }
}

enum Length {
    Checkpoint([u8; 4]),
    Identity([u8; 8]),
}

impl Length {
    const fn bytes(&self) -> &[u8] {
        match self {
            Self::Checkpoint(encoded) => encoded.as_slice(),
            Self::Identity(encoded) => encoded.as_slice(),
        }
    }
}

pub(crate) fn to_bytes<T: Serialize + ?Sized>(value: &T, format: Format) -> Result<Vec<u8>, Error> {
    let mut encoder = Encoder {
        out: Vec::new(),
        format,
        counts: Vec::new(),
    };
    value.serialize(&mut encoder)?;
    Ok(encoder.out)
}

fn gone_length() -> Error {
    Error::Custom(String::from("a length's place is gone"))
}

fn length_overflow() -> Error {
    Error::Custom(String::from("the length exceeds the encoding format"))
}

struct Encoder {
    out: Vec<u8>,
    format: Format,
    counts: Vec<Counted>,
}

impl Encoder {
    fn field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        value.serialize(self)
    }

    fn tag(&mut self, index: u32) -> Result<(), Error> {
        match self.format {
            Format::Checkpoint => self.out.push(checkpoint_tag(index)?),
            Format::Identity => self.out.extend_from_slice(&index.to_le_bytes()),
        }
        Ok(())
    }

    fn append(&mut self, bytes: &[u8]) {
        self.out.extend_from_slice(bytes);
    }
}

struct Counted {
    at: usize,
    count: usize,
}

impl Encoder {
    fn start(&mut self, len: Option<usize>) -> Result<&mut Self, Error> {
        if let Some(known_len) = len {
            let _ = self.format.length(known_len)?;
        }
        let at = self.out.len();
        let end = at
            .checked_add(self.format.length_width())
            .ok_or_else(length_overflow)?;
        self.out.resize(end, 0);
        self.counts.push(Counted { at, count: 0 });
        Ok(self)
    }

    fn element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        let Counted { at, count } = self.counts.pop().ok_or_else(gone_length)?;
        let counted = Counted {
            at,
            count: count.checked_add(1).ok_or_else(length_overflow)?,
        };
        self.counts.push(counted);
        self.field(value)
    }

    fn end_counted(&mut self) -> Result<(), Error> {
        let Counted { at, count } = self.counts.pop().ok_or_else(gone_length)?;
        let len = self.format.length(count)?;
        let length_bytes = len.bytes();
        let end = at
            .checked_add(length_bytes.len())
            .ok_or_else(length_overflow)?;
        let slot = self.out.get_mut(at..end).ok_or_else(gone_length)?;
        slot.copy_from_slice(length_bytes);
        Ok(())
    }
}

impl ser::Serializer for &mut Encoder {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    fn serialize_i8(self, value: i8) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_i16(self, value: i16) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_i32(self, value: i32) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_i64(self, value: i64) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_i128(self, value: i128) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_u8(self, value: u8) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_u16(self, value: u16) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_u32(self, value: u32) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_u64(self, value: u64) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_u128(self, value: u128) -> Result<(), Error> {
        self.append(&value.to_le_bytes());
        Ok(())
    }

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
        self.out.extend_from_slice(len.bytes());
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

    fn serialize_unit_struct(self, _name: &str) -> Result<(), Error> {
        Ok(())
    }

    fn serialize_unit_variant(self, _name: &str, index: u32, _variant: &str) -> Result<(), Error> {
        self.tag(index)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &str,
        value: &T,
    ) -> Result<(), Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &str,
        index: u32,
        _variant: &str,
        value: &T,
    ) -> Result<(), Error> {
        self.tag(index)?;
        value.serialize(self)
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Self, Error> {
        self.start(len)
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self, Error> {
        Ok(self)
    }

    fn serialize_tuple_struct(self, _name: &str, _len: usize) -> Result<Self, Error> {
        Ok(self)
    }

    fn serialize_tuple_variant(
        self,
        _name: &str,
        index: u32,
        _variant: &str,
        _len: usize,
    ) -> Result<Self, Error> {
        self.tag(index)?;
        Ok(self)
    }

    fn serialize_map(self, len: Option<usize>) -> Result<Self, Error> {
        self.start(len)
    }

    fn serialize_struct(self, _name: &str, _len: usize) -> Result<Self, Error> {
        Ok(self)
    }

    fn serialize_struct_variant(
        self,
        _name: &str,
        index: u32,
        _variant: &str,
        _len: usize,
    ) -> Result<Self, Error> {
        self.tag(index)?;
        Ok(self)
    }

    fn is_human_readable(&self) -> bool {
        false
    }
}

impl ser::SerializeSeq for &mut Encoder {
    type Ok = ();
    type Error = Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.element(value)
    }

    fn end(self) -> Result<(), Error> {
        self.end_counted()
    }
}

impl ser::SerializeMap for &mut Encoder {
    type Ok = ();
    type Error = Error;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
        self.element(key)
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.field(value)
    }

    fn end(self) -> Result<(), Error> {
        self.end_counted()
    }
}

impl ser::SerializeTuple for &mut Encoder {
    type Ok = ();
    type Error = Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.field(value)
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl ser::SerializeTupleStruct for &mut Encoder {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.field(value)
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl ser::SerializeTupleVariant for &mut Encoder {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.field(value)
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

fn skipped(key: &str) -> Error {
    Error::Custom(format!(
        "field {key} is skipped, which the format can't place"
    ))
}

impl ser::SerializeStruct for &mut Encoder {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        _key: &str,
        value: &T,
    ) -> Result<(), Error> {
        self.field(value)
    }

    fn skip_field(&mut self, key: &str) -> Result<(), Error> {
        Err(skipped(key))
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl ser::SerializeStructVariant for &mut Encoder {
    type Ok = ();
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        _key: &str,
        value: &T,
    ) -> Result<(), Error> {
        self.field(value)
    }

    fn skip_field(&mut self, key: &str) -> Result<(), Error> {
        Err(skipped(key))
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

fn checkpoint_tag(index: u32) -> Result<u8, Error> {
    u8::try_from(index)
        .map_err(|_| Error::Custom(format!("variant index {index} exceeds the checkpoint tag")))
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests;
