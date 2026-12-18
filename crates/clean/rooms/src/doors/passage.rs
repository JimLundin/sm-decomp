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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    pub doorway: DoorwayId,
    pub items_dark: ItemVisibility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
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

types::stored_choice!(ItemVisibility, false => Visible, true => Dark);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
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
#[serde(from = "bool", into = "bool")]
pub enum ArrivalPlacement {
    Pending,
    Placed,
}

types::stored_choice!(ArrivalPlacement, false => Pending, true => Placed);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum SilenceRequest {
    Unsent,
    Asked,
}

types::stored_choice!(SilenceRequest, false => Unsent, true => Asked);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum ArrivalMusic {
    Waiting,
    Started,
}

types::stored_choice!(ArrivalMusic, false => Waiting, true => Started);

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
        match work_starts_to(Self::BUILDING, Self::CONTENTS_WORK) {
            Some(starts) => starts,
            None => panic!("the contents work follows the load's work"),
        }
    };

    const fn next_work(self) -> Option<Self> {
        match self {
            Self::BeforeTheSlide(n) => Some(match n.successor() {
                Some(next) => Self::BeforeTheSlide(next),
                None => Self::Arriving {
                    placed: ArrivalPlacement::Placed,
                    n: WorkFrames::LOWEST,
                },
            }),
            Self::Arriving { placed, n } => match n.successor() {
                Some(next) => Some(Self::Arriving { placed, n: next }),
                None => None,
            },
            Self::Brightening(_)
            | Self::Darkening(_)
            | Self::Landing(_)
            | Self::Music { .. }
            | Self::Quieting { .. }
            | Self::Squaring => None,
        }
    }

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

    const fn is_arriving_at(self, at: Self) -> bool {
        matches!(
            (self, at),
            (Self::Arriving { n, .. }, Self::Arriving { n: at, .. }) if n.get() == at.get()
        )
    }
}

const fn work_starts_to(load: Phase, opportunity: Phase) -> Option<PopulationWorkStarts> {
    let mut phase = load;
    let mut starts: u16 = 0;
    while let Some(next) = phase.next_work() {
        phase = next;
        starts = starts.saturating_add(1);
        if phase.is_arriving_at(opportunity) {
            return PopulationWorkStarts::new(starts);
        }
    }
    None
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
