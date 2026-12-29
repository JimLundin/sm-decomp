use serde::de::{self, DeserializeOwned, DeserializeSeed, IntoDeserializer, Visitor};

use crate::{DecodeError, Error};

pub(crate) fn from_bytes<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    let mut input = Decoder {
        bytes: bytes.to_vec(),
        at: 0,
        lefts: Vec::new(),
    };
    let value = T::deserialize(&mut input).map_err(|error| match error {
        Error::Decode(cause) => cause,
        Error::Custom(_) => DecodeError::Refused,
    })?;
    match input.rest().len() {
        0 => Ok(value),
        left => Err(DecodeError::TrailingBytes(left)),
    }
}

struct Decoder {
    bytes: Vec<u8>,
    at: usize,
    lefts: Vec<usize>,
}

impl Decoder {
    fn rest(&self) -> &[u8] {
        match self.bytes.get(self.at..) {
            Some(rest) => rest,
            None => &[],
        }
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let (&bytes, _) = self
            .rest()
            .split_first_chunk::<N>()
            .ok_or(DecodeError::UnexpectedEnd)?;
        self.at = self.at.saturating_add(N);
        Ok(bytes)
    }

    fn take_slice(&mut self, len: usize) -> Result<&[u8], DecodeError> {
        let from = self.at;
        let to = from.checked_add(len).ok_or(DecodeError::UnexpectedEnd)?;
        let bytes = self.bytes.get(from..to).ok_or(DecodeError::UnexpectedEnd)?;
        self.at = to;
        Ok(bytes)
    }

    fn len(&mut self) -> Result<usize, Error> {
        let len = u32::from_le_bytes(self.take()?);
        usize::try_from(len).map_err(|_| Error::Decode(DecodeError::UnexpectedEnd))
    }

    fn tag(&mut self) -> Result<u8, Error> {
        let [tag] = self.take()?;
        Ok(tag)
    }

    fn close(&mut self) {
        self.lefts.truncate(self.lefts.len().saturating_sub(1));
    }

    fn left(&self) -> usize {
        self.lefts.last().copied().unwrap_or_default()
    }
}

impl<'de> de::SeqAccess<'de> for &mut Decoder {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        match self.lefts.pop() {
            Some(left @ 1..) => {
                self.lefts.push(left.saturating_sub(1));
                seed.deserialize(&mut **self).map(Some)
            }
            left => {
                self.lefts.extend(left);
                Ok(None)
            }
        }
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.left())
    }
}

impl<'de> de::MapAccess<'de> for &mut Decoder {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Error> {
        de::SeqAccess::next_element_seed(self, seed)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        seed.deserialize(&mut **self)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.left())
    }
}

impl<'de> de::EnumAccess<'de> for &mut Decoder {
    type Error = Error;
    type Variant = Self;

    fn variant_seed<V: DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, Self::Variant), Error> {
        let tag = self.tag()?;
        let index: de::value::U32Deserializer<Error> = u32::from(tag).into_deserializer();
        Ok((seed.deserialize(index)?, self))
    }
}

impl<'de> de::VariantAccess<'de> for &mut Decoder {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        Ok(())
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        seed.deserialize(self)
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, Error> {
        self.lefts.push(len);
        let visited = visitor.visit_seq(&mut *self);
        self.close();
        visited
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &[&str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.tuple_variant(fields.len(), visitor)
    }
}

fn undescribed() -> Error {
    Error::Custom(String::from(
        "the format doesn't describe itself: a type must say what it reads",
    ))
}

impl<'de> de::Deserializer<'de> for &mut Decoder {
    type Error = Error;

    fn deserialize_i8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_i8(i8::from_le_bytes(self.take()?))
    }

    fn deserialize_i16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_i16(i16::from_le_bytes(self.take()?))
    }

    fn deserialize_i32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_i32(i32::from_le_bytes(self.take()?))
    }

    fn deserialize_i64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_i64(i64::from_le_bytes(self.take()?))
    }

    fn deserialize_i128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_i128(i128::from_le_bytes(self.take()?))
    }

    fn deserialize_u8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_u8(u8::from_le_bytes(self.take()?))
    }

    fn deserialize_u16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_u16(u16::from_le_bytes(self.take()?))
    }

    fn deserialize_u32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_u32(u32::from_le_bytes(self.take()?))
    }

    fn deserialize_u64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_u64(u64::from_le_bytes(self.take()?))
    }

    fn deserialize_u128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_u128(u128::from_le_bytes(self.take()?))
    }

    fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        Err(undescribed())
    }

    fn deserialize_bool<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        Err(DecodeError::BooleanUnsupported.into())
    }

    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_f32(f32::from_bits(u32::from_le_bytes(self.take()?)))
    }

    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_f64(f64::from_bits(u64::from_le_bytes(self.take()?)))
    }

    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let code = u32::from_le_bytes(self.take()?);
        let character = char::from_u32(code)
            .ok_or_else(|| Error::Custom(format!("{code:#x} is not a character")))?;
        visitor.visit_char(character)
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let len = self.len()?;
        let bytes = self.take_slice(len)?;
        let text = std::str::from_utf8(bytes)
            .map_err(|_| Error::Custom(String::from("a string isn't UTF-8")))?;
        visitor.visit_str(text)
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_str(visitor)
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let len = self.len()?;
        visitor.visit_bytes(self.take_slice(len)?)
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_bytes(visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.tag()? {
            0 => visitor.visit_none(),
            1 => visitor.visit_some(self),
            tag => Err(Error::Decode(DecodeError::UnknownVariant {
                type_name: "Option",
                tag,
            })),
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_unit()
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _name: &str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_unit()
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let len = self.len()?;
        self.deserialize_tuple(len, visitor)
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, Error> {
        self.lefts.push(len);
        let visited = visitor.visit_seq(&mut *self);
        self.close();
        visited
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &str,
        len: usize,
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.deserialize_tuple(len, visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let left = self.len()?;
        self.lefts.push(left);
        let visited = visitor.visit_map(&mut *self);
        self.close();
        visited
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &str,
        fields: &[&str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.deserialize_tuple(fields.len(), visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &[&str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        match self.rest().first() {
            Some(&tag) if usize::from(tag) >= variants.len() => {
                Err(Error::Decode(DecodeError::UnknownVariant {
                    type_name: name,
                    tag,
                }))
            }
            _ => visitor.visit_enum(self),
        }
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        Err(undescribed())
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        Err(undescribed())
    }

    fn is_human_readable(&self) -> bool {
        false
    }
}
