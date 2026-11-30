use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomSeeds {
    pub seed: Vec<RoomSeed>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomSeed {
    pub room_index: u32,
    pub room: Room,
    pub movie_frame: u64,
    pub nmi: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Room(pub u32);

impl TryFrom<String> for Room {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let digits = text.len() == 4
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte));
        u32::from_str_radix(&text, 16)
            .ok()
            .filter(|_| digits)
            .map(Self)
            .ok_or_else(|| format!("{text:?} is not four uppercase hexadecimal digits"))
    }
}

impl RoomSeeds {
    pub fn parse(text: &str) -> Result<Self, String> {
        let table: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        let mut indices = BTreeSet::new();
        if let Some(seed) = table
            .seed
            .iter()
            .find(|seed| !indices.insert(seed.room_index))
        {
            return Err(format!("seed {} given twice", seed.room_index));
        }
        Ok(table)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        std::fs::read_to_string(path)
            .map_err(|error| error.to_string())
            .and_then(|text| Self::parse(&text))
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

#[cfg(test)]
mod tests;
