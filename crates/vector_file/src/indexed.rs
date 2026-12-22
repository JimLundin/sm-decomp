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
        if by_index.len() != supplied {
            return Err("duplicate index");
        }
        Ok(Self(by_index))
    }
}

#[cfg(test)]
mod tests {
    use super::Indexed;

    #[derive(serde::Deserialize)]
    struct Row {
        slots: Indexed<u16>,
    }

    #[test]
    fn sparse_indices_are_bytes_and_each_has_one_value() {
        let row = toml::from_str::<Row>("slots = [[255, 9], [0, 4]]").unwrap();
        assert_eq!(row.slots.0.get(&0), Some(&4));
        assert_eq!(row.slots.0.get(&255), Some(&9));
        assert!(
            toml::from_str::<Row>("slots = []")
                .unwrap()
                .slots
                .0
                .is_empty()
        );
        for bad in ["[[1, 1], [1, 2]]", "[[256, 9]]", "[[-1, 3]]", "[[1]]"] {
            assert!(toml::from_str::<Row>(&format!("slots = {bad}")).is_err());
        }
    }
}
