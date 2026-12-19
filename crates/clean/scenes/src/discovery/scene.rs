use serde::{Deserialize, Serialize};

use crate::discovery::state::{Offset, RoomPoint};
use types::QueueAllowance;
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

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct SoundRef(pub u16);

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct SoundOffer {
    pub sound: SoundRef,
    pub allowance: QueueAllowance,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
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
        let step = usize::from(step);
        if step == self.leading.len() {
            return Some(self.last);
        }
        self.leading.get(step).copied()
    }

    #[must_use]
    pub fn at_or_last(&self, step: u16) -> Offset {
        self.at(step).unwrap_or(self.last)
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct FragmentContent {
    pub sprite: SpriteRef,
    pub anchor: RoomPoint,
    pub drift: Offset,
    pub track: Track,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct DropletContent {
    pub sprite: SpriteRef,
    pub drift: Offset,
    pub track: Track,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ShellPictures {
    pub closed: SpriteRef,
    pub hatch: PictureShow,
    pub spent: SpriteRef,
    pub scatter_at: u16,
    pub release_at: u16,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryScene {
    pub home: RoomPoint,
    pub shell: ShellPictures,
    pub baby: PictureShow,
    pub fragments: Vec<FragmentContent>,
    pub droplets: Vec<DropletContent>,
    pub splash: PictureShow,
    pub hatch_sound: SoundOffer,
    pub cry_sound: SoundOffer,
}
