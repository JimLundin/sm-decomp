use core::num;
use serde::{Deserialize, Serialize};

use crate::refusal::SceneDataFault;

use types::program::Cursor;
use types::{Fixed, Pair, Parts};
const SUBPIXELS_PER_EIGHTH: i32 = 8_192;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coord(pub i32);

impl Coord {
    const fn fixed(self) -> Fixed {
        num::Wrapping(self.0.cast_unsigned())
    }

    #[must_use]
    pub fn whole(self) -> i32 {
        let num::Wrapping(pixel) = self.fixed().pixel();
        i32::from(pixel.cast_signed())
    }

    #[must_use]
    pub fn snapped(self) -> Self {
        let num::Wrapping(snapped) = self.fixed().with_sub(0);
        Self(snapped.cast_signed())
    }

    #[must_use]
    pub fn moved(self, Offset(by): Offset) -> Self {
        let num::Wrapping(moved) = self.fixed() + num::Wrapping(by.cast_unsigned());
        Self(moved.cast_signed())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offset(pub i32);

pub type RoomPoint = Pair<Coord>;

pub trait RoomPointParts {
    #[must_use]
    fn whole(self) -> Pair<i32>;
    #[must_use]
    fn snapped(self) -> Self;
}

impl RoomPointParts for RoomPoint {
    fn whole(self) -> Pair<i32> {
        Pair {
            x: self.x.whole(),
            y: self.y.whole(),
        }
    }

    fn snapped(self) -> Self {
        Self {
            x: self.x.snapped(),
            y: self.y.snapped(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Speed(pub i8);

impl Speed {
    pub const STILL: Self = Self(0);

    #[must_use]
    pub fn per_frame(self) -> Offset {
        Offset(i32::from(self.0).wrapping_mul(SUBPIXELS_PER_EIGHTH))
    }

    #[must_use]
    pub const fn negative(self) -> bool {
        self.0 < 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Egg {
    Absent,
    Waiting,
    Hatching { age: u16, show: Cursor },
    Spent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slime {
    Clinging,
    Shed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BabyMotion {
    Inside,
    Rising { vertical: Speed, slime: Slime },
    Hovering { left: u8 },
    Following { velocity: Pair<Speed>, cry: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pulse {
    Unseen,
    Showing(Cursor),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hatchling {
    pub place: RoomPoint,
    pub motion: BabyMotion,
    pub pulse: Pulse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PieceId(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlyingFragment {
    pub identity: PieceId,
    pub place: RoomPoint,
    pub steps: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DropletStage {
    Falling { steps: u16 },
    Splashing { show: Cursor },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlimeDroplet {
    pub identity: PieceId,
    pub place: RoomPoint,
    pub stage: DropletStage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<T>")]
pub struct Cohort<T, const MOST: usize>(Vec<T>);

impl<T, const MOST: usize> Cohort<T, MOST> {
    #[must_use]
    pub const fn empty() -> Self {
        Self(Vec::new())
    }

    #[must_use]
    pub fn new(pieces: Vec<T>) -> Option<Self> {
        if pieces.len() > MOST {
            None
        } else {
            Some(Self(pieces))
        }
    }

    #[must_use]
    pub fn gathered(pieces: impl IntoIterator<Item = T>) -> Self {
        Self(pieces.into_iter().take(MOST).collect())
    }

    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }

    pub fn update(&mut self, next: impl FnMut(T) -> Option<T>) {
        self.0 = self.0.drain(..).filter_map(next).collect();
    }
}

impl<T, const MOST: usize> TryFrom<Vec<T>> for Cohort<T, MOST> {
    type Error = SceneDataFault;

    fn try_from(pieces: Vec<T>) -> Result<Self, Self::Error> {
        Self::new(pieces).ok_or(SceneDataFault::CohortSize)
    }
}

pub const MOST_FRAGMENTS: usize = 6;
pub const MOST_DROPLETS: usize = 4;

pub type Fragments = Cohort<FlyingFragment, MOST_FRAGMENTS>;
pub type Droplets = Cohort<SlimeDroplet, MOST_DROPLETS>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoveryOrder {
    SceneFirst,
    SamusFirst,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryState {
    pub egg: Egg,
    pub baby: Option<Hatchling>,
    pub fragments: Fragments,
    pub droplets: Droplets,
    pub order: DiscoveryOrder,
}

impl DiscoveryState {
    #[must_use]
    pub const fn dormant() -> Self {
        Self {
            egg: Egg::Absent,
            baby: None,
            fragments: Cohort::empty(),
            droplets: Cohort::empty(),
            order: DiscoveryOrder::Hidden,
        }
    }
}
