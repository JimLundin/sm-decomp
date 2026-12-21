use render::level_lines::PassagePicture;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{DoorwayId, Fixed, Heading, Pair, Position, Px};

use sound::MusicRequest;

use crate::doors::colours::FadeTime;
use crate::doors::contents::ContentsProgress;
use crate::loader::request::PopulationWorkStarts;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Doors {
    Play,
    Passing(Passage),
}

impl Doors {
    #[must_use]
    pub const fn doorway(&self) -> Option<DoorwayId> {
        match self {
            Self::Play => None,
            Self::Passing(passage) => Some(passage.door.doorway),
        }
    }

    #[must_use]
    pub const fn brightening(&self) -> bool {
        matches!(
            self,
            Self::Passing(Passage {
                phase: Phase::Brightening(_),
                ..
            })
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    pub phase: Phase,
    pub door: Door,
    pub arrival: Option<Arrival>,
    pub slide_frames: u16,
    #[serde(default)]
    pub contents: ContentsProgress,
    #[serde(default)]
    pub pending_music: Vec<MusicRequest>,
    #[serde(default)]
    pub pending_draws: u16,
}

impl Passage {
    #[must_use]
    pub const fn through(door: Door) -> Self {
        Self {
            phase: Phase::Quieting {
                asked: SilenceRequest::Unsent,
            },
            door,
            arrival: None,
            slide_frames: 0,
            contents: ContentsProgress::BeforeSet,
            pending_music: Vec::new(),
            pending_draws: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    pub doorway: DoorwayId,
    pub items_dark: ItemVisibility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemVisibility {
    Visible,
    Dark,
}

impl ItemVisibility {
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DoorRule {
    FromCeresElevatorShaft,
    Nothing,
    ToCeresElevatorShaft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Arriving {
        placed: ArrivalPlacement,
        n: WorkFrames<LAST_ARRIVING>,
    },
    BeforeTheSlide(WorkFrames<LAST_BEFORE_THE_SLIDE>),
    Brightening(FadeTime),
    Darkening(FadeTime),
    Landing(WorkFrames<LAST_LANDING>),
    Music {
        started: ArrivalMusic,
    },
    Quieting {
        asked: SilenceRequest,
    },
    Squaring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrivalPlacement {
    Pending,
    Placed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SilenceRequest {
    Unsent,
    Asked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrivalMusic {
    Waiting,
    Started,
}

pub const LAST_BEFORE_THE_SLIDE: u16 = 2;
const BUILDING_FRAME: u16 = 1;
const CONTENTS_WORK_FRAME: u16 = 1;
pub const LAST_ARRIVING: u16 = 2;
pub const LAST_LANDING: u16 = 1;

impl Phase {
    pub const BUILDING: Self = Self::BeforeTheSlide(WorkFrames::constant::<BUILDING_FRAME>());
    pub const CONTENTS_WORK: Self = Self::Arriving {
        placed: ArrivalPlacement::Placed,
        n: WorkFrames::constant::<CONTENTS_WORK_FRAME>(),
    };
    pub const POPULATION_WORK_STARTS: PopulationWorkStarts = const {
        let before_slide = LAST_BEFORE_THE_SLIDE.strict_sub(BUILDING_FRAME);
        let through_contents = CONTENTS_WORK_FRAME.strict_add(1);
        match PopulationWorkStarts::new(before_slide.strict_add(through_contents)) {
            Some(starts) => starts,
            None => panic!("the contents work follows the load's work"),
        }
    };

    pub(crate) const fn picture(self) -> PassagePicture {
        match self {
            Self::BeforeTheSlide(_) => PassagePicture::KeepsOldFront,
            Self::Arriving { n, .. } if n.get() == WorkFrames::<LAST_ARRIVING>::LOWEST.get() => {
                PassagePicture::KeepsOldFront
            }
            Self::Arriving { .. }
            | Self::Brightening(_)
            | Self::Darkening(_)
            | Self::Landing(_)
            | Self::Music { .. }
            | Self::Quieting { .. }
            | Self::Squaring => PassagePicture::FollowsDestination,
        }
    }
}

pub type WorkFrames<const LAST: u16> = Bounded<u8, 0, LAST>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub way: Heading,
    pub view: Pair<Px>,
    pub speed: Option<Fixed>,
    pub spawn: Option<Position>,
    pub escape_route: EscapeRoute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EscapeRoute {
    Elsewhere,
    FallingTilesToElevator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeContext {
    NoEscape,
    Escaping,
}

impl Arrival {
    pub(crate) const fn down_the_shaft(&self, escape: EscapeContext) -> bool {
        matches!(
            (self.way, self.escape_route, escape),
            (
                Heading::Left,
                EscapeRoute::FallingTilesToElevator,
                EscapeContext::Escaping
            )
        )
    }
}
