use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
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

pub struct MovieSeeds {
    by_capture: BTreeMap<String, Vec<RoomSeed>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MovieTable {
    seed: Vec<SharedSeed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SharedSeed {
    room: Room,
    movie_frame: u64,
    capture: BTreeMap<String, CaptureSeed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaptureSeed {
    room_index: u32,
    nmi: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Room(pub u32);

impl TryFrom<String> for Room {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        u32::from_str_radix(&text, 16)
            .ok()
            .filter(|_| is_room_text(&text))
            .map(Self)
            .ok_or_else(|| format!("{text:?} is not four uppercase hexadecimal digits"))
    }
}

fn is_room_text(text: &str) -> bool {
    text.len() == 4
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte))
}

fn check_indices(seeds: &[RoomSeed]) -> Result<(), String> {
    seeds
        .iter()
        .try_fold(BTreeSet::new(), seen_index)
        .and(Ok(()))
}

fn seen_index(mut indices: BTreeSet<u32>, seed: &RoomSeed) -> Result<BTreeSet<u32>, String> {
    if indices.insert(seed.room_index) {
        Ok(indices)
    } else {
        Err(format!("seed {} given twice", seed.room_index))
    }
}

fn read<T>(path: &Path, parse: impl FnOnce(&str) -> Result<T, String>) -> Result<T, String> {
    std::fs::read_to_string(path)
        .map_err(|error| error.to_string())
        .and_then(|text| parse(&text))
        .map_err(|error| format!("{}: {error}", path.display()))
}

impl MovieSeeds {
    fn add_captures(&mut self, seed: SharedSeed) -> Result<(), String> {
        if seed.capture.is_empty() {
            Err(format!(
                "seed at frame {} has no captures",
                seed.movie_frame
            ))
        } else {
            self.add_each(seed);
            Ok(())
        }
    }

    fn add_each(&mut self, seed: SharedSeed) {
        for (name, entry) in seed.capture {
            self.by_capture.entry(name).or_default().push(RoomSeed {
                room_index: entry.room_index,
                room: seed.room,
                movie_frame: seed.movie_frame,
                nmi: entry.nmi,
            });
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let table: MovieTable = toml::from_str(text).map_err(|error| error.to_string())?;
        let mut seeds = Self {
            by_capture: BTreeMap::new(),
        };
        for seed in table.seed {
            seeds.add_captures(seed)?;
        }
        for (name, captured_rows) in &seeds.by_capture {
            check_indices(captured_rows).map_err(|error| format!("capture {name}: {error}"))?;
        }
        Ok(seeds)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        read(path, Self::parse)
    }

    pub fn capture(&self, name: &str) -> Option<&[RoomSeed]> {
        self.by_capture.get(name).map(Vec::as_slice)
    }

    pub fn into_captures(self) -> BTreeMap<String, Vec<RoomSeed>> {
        self.by_capture
    }
}

impl RoomSeeds {
    pub fn parse(text: &str) -> Result<Self, String> {
        let table: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        check_indices(&table.seed)?;
        Ok(table)
    }

    pub fn read_for(path: &Path, directory: &Path) -> Result<Self, String> {
        read(path, |text| Self::parse_for(text, directory))
    }

    fn parse_for(text: &str, directory: &Path) -> Result<Self, String> {
        Self::parse(text)
            .or_else(|legacy_error| Self::parse_capture_for(text, directory, &legacy_error))
    }

    fn parse_capture_for(text: &str, directory: &Path, legacy_error: &str) -> Result<Self, String> {
        let mut captures = MovieSeeds::parse(text)
            .map_err(|error| format!("capture table: {error}; standalone table: {legacy_error}"))?
            .into_captures();
        let seed = match captures.len() {
            1 => captures.into_values().next(),
            _ => directory
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| captures.remove(name)),
        }
        .ok_or_else(|| format!("no capture for directory {}", directory.display()))?;
        Ok(Self { seed })
    }
}

#[cfg(test)]
mod tests;
