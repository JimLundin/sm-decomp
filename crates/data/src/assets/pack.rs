use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Content;
use super::audio::{MusicEvent, MusicalPitch};
use super::flight::SpritePictures;
use crate::spritemap::{SpriteAttributes, Spritemap};

pub const PACK_VERSION: u16 = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    pub sprites: BTreeMap<String, Vec<SpriteAttributes>>,
    pub music: BTreeMap<String, Vec<MusicalPitch>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Encoding(canonical::DecodeError),
    Version(u16),
    UnknownSprite(String),
    InvalidSprite(String),
    UnknownMusic(String),
    InvalidMusic(String),
}

impl Pack {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        canonical::to_bytes(&(PACK_VERSION, self))
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, Fault> {
        let (version, pack) = canonical::from_bytes(bytes).map_err(Fault::Encoding)?;
        if version != PACK_VERSION {
            return Err(Fault::Version(version));
        }
        Ok(pack)
    }

    pub fn overlay(&self, vanilla: &Content) -> Result<Content, Fault> {
        let mut content = vanilla.clone();
        for (name, replacement) in &self.sprites {
            let map = sprite(&mut content.looks.flight, name)
                .ok_or_else(|| Fault::UnknownSprite(name.clone()))?;
            if !replace_sprite(map, replacement) {
                return Err(Fault::InvalidSprite(name.clone()));
            }
        }
        for (name, replacement) in &self.music {
            if *name != content.sound.music_reply.identity {
                return Err(Fault::UnknownMusic(name.clone()));
            }
            let notes = content
                .sound
                .content
                .tracks
                .iter_mut()
                .flat_map(|track| track.phrases.iter_mut().flatten())
                .filter_map(|event| {
                    if let MusicEvent::Tone(pitch) = event {
                        Some(pitch)
                    } else {
                        None
                    }
                });
            let mut replacement = replacement.iter();
            for note in notes {
                *note = *replacement
                    .next()
                    .ok_or_else(|| Fault::InvalidMusic(name.clone()))?;
            }
            if replacement.next().is_some() {
                return Err(Fault::InvalidMusic(name.clone()));
            }
        }
        Ok(content)
    }
}

fn sprite<'a>(pictures: &'a mut SpritePictures, name: &str) -> Option<&'a mut Spritemap> {
    Some(match name {
        "FlightRushingStars" => &mut pictures.rushing.map,
        "FlightLargeAsteroids" => &mut pictures.large_asteroids.map,
        "FlightStation" => &mut pictures.station.map,
        "FlightSmallAsteroids" => &mut pictures.small_asteroids.map,
        "FlightVortexFirst" => &mut pictures.vortex.map,
        "FlightVortexSecond" => &mut pictures.alternate_vortex,
        "FlightDistantStars" => &mut pictures.distant_stars.map,
        _ => return None,
    })
}

fn replace_sprite(map: &mut Spritemap, replacement: &[SpriteAttributes]) -> bool {
    if map.entries.len() != replacement.len()
        || replacement
            .iter()
            .any(|look| look.tile > 511 || look.palette > 7 || look.priority > 3)
    {
        return false;
    }
    for (piece, &look) in map.entries.iter_mut().zip(replacement) {
        piece.attributes = look;
    }
    true
}
