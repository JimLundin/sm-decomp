use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{DoorwayId, Fixed, Heading, Pair, Position, Px};

use crate::doors::colours::FadeTime;
use crate::doors::contents::ContentsProgress;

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
    #[serde(default)]
    pub contents: ContentsProgress,
}

impl Passage {
    #[must_use]
    pub const fn through(door: Door) -> Self {
        Self {
            phase: Phase::Quieting { asked: false },
            door,
            arrival: None,
            slide_frames: 0,
            contents: ContentsProgress::BeforeSet,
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
    Arriving {
        placed: bool,
        n: WorkFrames<LAST_ARRIVING>,
    },
    BeforeTheSlide(WorkFrames<LAST_BEFORE_THE_SLIDE>),
    Brightening(FadeTime),
    Darkening(FadeTime),
    Landing(WorkFrames<LAST_LANDING>),
    Music {
        started: bool,
    },
    Quieting {
        asked: bool,
    },
    Squaring,
}

pub const LAST_BEFORE_THE_SLIDE: u16 = 2;
const BUILDING_FRAME: u16 = 1;
const CONTENTS_WORK_FRAME: u16 = 1;
pub const LAST_ARRIVING: u16 = 2;
pub const LAST_LANDING: u16 = 1;

impl Phase {
    /// The frame of work that asks for the next room (`Building`).
    pub const BUILDING: Self = Self::BeforeTheSlide(WorkFrames::constant::<BUILDING_FRAME>());
    /// `Arriving`'s second frame of work, the one whose cuts reach the contents opportunities.
    pub const CONTENTS_WORK: Self = Self::Arriving {
        placed: true,
        n: WorkFrames::constant::<CONTENTS_WORK_FRAME>(),
    };
}

pub type WorkFrames<const LAST: u16> = Bounded<u8, 0, LAST>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub way: Heading,
    pub view: Pair<Px>,
    pub speed: Option<Fixed>,
    pub spawn: Option<Position>,
}
