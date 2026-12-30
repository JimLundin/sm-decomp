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
    pub const fn is_brightening(&self) -> bool {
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
    pub contents: ContentsProgress,
    pub pending_music: Vec<MusicRequest>,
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
    FromCeresShaft,
    Nothing,
    ToCeresShaft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Arriving {
        placed: ArrivalPlacement,
        n: ArrivingFrames,
    },
    BeforeTheSlide(BeforeSlideFrames),
    Brightening(FadeTime),
    Darkening(FadeTime),
    Landing(LandingFrames),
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

pub const LAST_BEFORE_SLIDE: u16 = 2;
const BUILDING_FRAME: u16 = 1;
const CONTENTS_WORK_FRAME: u16 = 1;
pub const LAST_ARRIVING: u16 = 2;
pub const LAST_LANDING: u16 = 1;
const WORK_BEFORE_SLIDE: u16 = LAST_BEFORE_SLIDE.strict_sub(BUILDING_FRAME);
const WORK_THROUGH_CONTENTS: u16 = CONTENTS_WORK_FRAME.strict_add(1);

impl Phase {
    pub const BUILDING: Self =
        Self::BeforeTheSlide(BeforeSlideFrames::constant::<BUILDING_FRAME>());
    pub const CONTENTS_WORK: Self = Self::Arriving {
        placed: ArrivalPlacement::Placed,
        n: ArrivingFrames::constant::<CONTENTS_WORK_FRAME>(),
    };
    pub const POPULATION_WORK_STARTS: PopulationWorkStarts =
        PopulationWorkStarts::new(WORK_BEFORE_SLIDE.strict_add(WORK_THROUGH_CONTENTS))
            .expect("the contents work follows the load's work");

    pub(crate) const fn picture(self) -> PassagePicture {
        match self {
            Self::BeforeTheSlide(_)
            | Self::Arriving {
                n: ArrivingFrames::LOWEST,
                ..
            } => PassagePicture::KeepsOldFront,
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

pub type BeforeSlideFrames = Bounded<u8, 0, LAST_BEFORE_SLIDE>;
pub type ArrivingFrames = Bounded<u8, 0, LAST_ARRIVING>;
pub type LandingFrames = Bounded<u8, 0, LAST_LANDING>;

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
    FallingTiles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeContext {
    NoEscape,
    Escaping,
}

impl Arrival {
    pub(crate) const fn is_shaft_descent(&self, escape: EscapeContext) -> bool {
        matches!(
            (self.way, self.escape_route, escape),
            (
                Heading::Left,
                EscapeRoute::FallingTiles,
                EscapeContext::Escaping
            )
        )
    }
}
