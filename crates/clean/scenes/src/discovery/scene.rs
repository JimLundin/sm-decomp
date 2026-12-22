use serde::{Deserialize, Serialize};

use crate::discovery::state::{Offset, RoomPoint};
use sound::EffectOffer;
use types::program::Program;
use types::program::clip::Clip;

pub type PictureShow = Program<Clip<SpriteRef>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteRef {
    pub drawing: DrawingRef,
    pub palette: PaletteRef,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Track {
    leading: Vec<Offset>,
    last: Offset,
}

impl Track {
    #[must_use]
    pub fn new(mut steps: Vec<Offset>) -> Option<Self> {
        let last = steps.pop()?;
        Some(Self {
            leading: steps,
            last,
        })
    }

    #[must_use]
    pub fn at(&self, step: u16) -> Option<Offset> {
        let index = usize::from(step);
        if index == self.leading.len() {
            return Some(self.last);
        }
        self.leading.get(index).copied()
    }

    #[must_use]
    pub fn at_or_last(&self, step: u16) -> Offset {
        self.at(step).unwrap_or(self.last)
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct FragmentContent {
    pub sprite: SpriteRef,
    pub anchor: RoomPoint,
    pub drift: Offset,
    pub track: Track,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct DropletContent {
    pub sprite: SpriteRef,
    pub drift: Offset,
    pub track: Track,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct ShellPictures {
    pub closed: SpriteRef,
    pub hatch: PictureShow,
    pub spent: SpriteRef,
    pub scatter_at: u16,
    pub release_at: u16,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct DiscoveryScene {
    pub home: RoomPoint,
    pub shell: ShellPictures,
    pub baby: PictureShow,
    pub fragments: Vec<FragmentContent>,
    pub droplets: Vec<DropletContent>,
    pub splash: PictureShow,
    pub hatch_sound: EffectOffer,
    pub cry_sound: EffectOffer,
}
