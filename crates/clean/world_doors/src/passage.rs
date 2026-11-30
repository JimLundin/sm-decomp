use types::{DoorwayId, Fixed, Heading, Pair, Position, Px};

use crate::colours::FadeTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doors {
    Play,
    Passing(Passage),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passage {
    pub phase: Phase,
    pub door: Door,
    pub arrival: Option<Arrival>,
    pub slide_frames: u16,
}

impl Passage {
    #[must_use]
    pub const fn through(door: Door) -> Self {
        Self {
            phase: Phase::Quieting { asked: false },
            door,
            arrival: None,
            slide_frames: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Door {
    pub doorway: DoorwayId,
    pub items_dark: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Arriving { placed: bool, fetching: Fetching },
    BeforeTheSlide(WorkFrames<LAST_BEFORE_THE_SLIDE>),
    Brightening(FadeTime),
    Darkening(FadeTime),
    Landing(WorkFrames<LAST_LANDING>),
    Music { started: bool },
    Quieting { asked: bool },
    Squaring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetching {
    Contents,
    Done,
    Tiles,
}

pub const LAST_BEFORE_THE_SLIDE: u8 = 2;
pub const LAST_LANDING: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkFrames<const LAST: u8>(u8);

impl<const LAST: u8> WorkFrames<LAST> {
    pub const FIRST: Self = Self(0);

    #[must_use]
    pub const fn new(n: u8) -> Option<Self> {
        if n <= LAST { Some(Self(n)) } else { None }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn next(self) -> Option<Self> {
        self.0.checked_add(1).and_then(Self::new)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub way: Heading,
    pub view: Pair<Px>,
    pub speed: Option<Fixed>,
    /// Samus's authored position in the destination room, including fractions.
    pub spawn: Option<Position>,
}
