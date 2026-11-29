//! A movie's room seeds (`movies/room-seeds-<capture>.toml`): the room captures its seeds come
//! from, each the room the game entered and the movie frame the capture followed.

use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

/// A room-seed table.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomSeeds {
    /// The seeds, each index once.
    pub seed: Vec<RoomSeed>,
}

/// One room capture.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomSeed {
    /// The capture's index within its table, counted from 1.
    pub room_index: u32,
    /// The room the game entered (`$7E:079B`).
    pub room: Room,
    /// The movie frame (1-based) the capture followed.
    pub movie_frame: u64,
    /// The game's frame counter (`$7E:05B6`) at the capture.
    pub nmi: Option<u16>,
}

/// A room id, written as four uppercase hexadecimal digits.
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
    /// Parse a room-seed table.
    ///
    /// # Errors
    /// Text that is no table, or an index given twice.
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

    /// Read the room-seed table at `path`.
    ///
    /// # Errors
    /// An unreadable file, or the errors of [`RoomSeeds::parse`], naming the path.
    pub fn read(path: &Path) -> Result<Self, String> {
        std::fs::read_to_string(path)
            .map_err(|error| error.to_string())
            .and_then(|text| Self::parse(&text))
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

#[cfg(test)]
mod tests;
