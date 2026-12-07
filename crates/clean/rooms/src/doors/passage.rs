use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{DoorwayId, Fixed, Heading, Pair, Position, Px};

use crate::doors::colours::FadeTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Doors {
    Play,
    Passing(Passage),
}

impl Doors {
    #[must_use]
    pub const fn doorway(self) -> Option<DoorwayId> {
        match self {
            Self::Play => None,
            Self::Passing(passage) => Some(passage.door.doorway),
        }
    }

    #[must_use]
    pub const fn brightening(self) -> bool {
        matches!(
            self,
            Self::Passing(Passage {
                phase: Phase::Brightening(_),
                ..
            })
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    pub doorway: DoorwayId,
    pub items_dark: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorRule {
    FromCeresElevatorShaft,
    Nothing,
    ToCeresElevatorShaft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fetching {
    Contents,
    Done,
    Tiles,
}

pub const LAST_BEFORE_THE_SLIDE: u16 = 2;
pub const LAST_LANDING: u16 = 1;

pub type WorkFrames<const LAST: u16> = Bounded<u8, 0, LAST>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub way: Heading,
    pub view: Pair<Px>,
    pub speed: Option<Fixed>,
    pub spawn: Option<Position>,
}
