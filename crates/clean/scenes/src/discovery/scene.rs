use core::{iter, num};

use crate::discovery::state::{Offset, RoomPoint};
use types::QueueAllowance;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawingRef(pub u16);

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteRef(pub u16);

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteRef {
    pub drawing: DrawingRef,
    pub palette: PaletteRef,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundRef(pub u16);

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundOffer {
    pub sound: SoundRef,
    pub allowance: QueueAllowance,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub sprite: SpriteRef,
    pub hold: num::NonZeroU16,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Animation {
    first: Shown,
    rest: Vec<Shown>,
}

impl Animation {
    #[must_use]
    pub const fn new(first: Shown, rest: Vec<Shown>) -> Self {
        Self { first, rest }
    }

    fn pictures(&self) -> impl Iterator<Item = &Shown> {
        iter::once(&self.first).chain(&self.rest)
    }

    #[must_use]
    pub fn length(&self) -> num::NonZeroU32 {
        self.rest
            .iter()
            .fold(num::NonZeroU32::from(self.first.hold), |sum, shown| {
                sum.saturating_add(u32::from(shown.hold.get()))
            })
    }

    #[must_use]
    pub fn holds(&self, age: u16) -> bool {
        u32::from(age) < self.length().get()
    }

    #[must_use]
    pub fn picture_at(&self, age: u16) -> Option<SpriteRef> {
        let mut start = 0_u32;
        self.pictures()
            .find(|shown| {
                start = start.saturating_add(u32::from(shown.hold.get()));
                u32::from(age) < start
            })
            .map(|shown| shown.sprite)
    }

    #[must_use]
    pub fn looped_after(&self, age: u16) -> u16 {
        let next = u32::from(age).saturating_add(1) % self.length();
        u16::try_from(next).unwrap_or(u16::MAX)
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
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
    pub hatch: Animation,
    pub spent: SpriteRef,
    pub scatter_at: u16,
    pub release_at: u16,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryScene {
    pub home: RoomPoint,
    pub shell: ShellPictures,
    pub baby: Animation,
    pub fragments: Vec<FragmentContent>,
    pub droplets: Vec<DropletContent>,
    pub splash: Animation,
    pub hatch_sound: SoundOffer,
    pub cry_sound: SoundOffer,
}
