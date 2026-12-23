use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(try_from = "Vec<(u8, T)>", bound(deserialize = "T: Deserialize<'de>"))]
pub struct Indexed<T>(pub BTreeMap<u8, T>);

impl<T> TryFrom<Vec<(u8, T)>> for Indexed<T> {
    type Error = &'static str;

    fn try_from(values: Vec<(u8, T)>) -> Result<Self, Self::Error> {
        let supplied = values.len();
        let by_index = BTreeMap::from_iter(values);
        if by_index.len() == supplied {
            Ok(Self(by_index))
        } else {
            Err("duplicate index")
        }
    }
}

#[cfg(test)]
mod tests;
