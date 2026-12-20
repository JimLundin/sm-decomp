use std::collections::BTreeMap;
use std::sync::Arc;

use player::appearance::{BodyLook, Clip, ElevatorArt, Figure, MountedFrame, Paces};

use super::{TileStrip, TileUpload, map};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    pub clips: Arc<Clips>,
    pub uploads: Arc<[TileUpload]>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct FigureClip {
    pub figure: Figure,
    pub clip: Clip,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Clips {
    figures: Vec<FigureClip>,
    pub paces: Paces,
}

impl Clips {
    pub fn new(figures: Vec<FigureClip>, paces: Paces) -> Result<Self, Figure> {
        let mut clips = Self {
            figures: Vec::with_capacity(figures.len()),
            paces,
        };
        for entry in figures {
            match clips.get(entry.figure) {
                Some(clip) if *clip != entry.clip => return Err(entry.figure),
                Some(_) => (),
                None => clips.figures.push(entry),
            }
        }
        Ok(clips)
    }

    #[must_use]
    pub fn get(&self, figure: Figure) -> Option<&Clip> {
        self.figures
            .iter()
            .find(|entry| entry.figure == figure)
            .map(|entry| &entry.clip)
    }

    #[must_use]
    pub fn frame(&self, look: BodyLook) -> Option<&MountedFrame> {
        self.get(map::shown_figure(look.figure))?.frame(look.step)
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub pictures: ElevatorArt<StandingStripId>,
    pub uploads: BTreeMap<StandingStripId, TileStrip>,
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub struct StandingStripId(pub u16);
