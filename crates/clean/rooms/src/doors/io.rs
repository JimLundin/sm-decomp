use camera::{ExposureTurn, ViewPosition};
use enum_map::Enum;
use render::level_lines::{BackPreparation, PassagePicture, ShaftDeparture};
use render::{PALETTE_SLOTS, Palettes};
use sound::{EffectOffer, MusicReply, MusicRequest};
use types::{DoorwayId, Fixed, Heading, Pair, Position, Px, Set, Side};

use crate::doors::colours::ColourGroup;
use crate::doors::contents::{ContentsOpportunity, ContentsProgress};
use crate::doors::music::RoomMusic;
use crate::doors::passage::{Arrival, Doors, EscapeContext, Passage};
use crate::doors::touch::FrameOfPlay;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub her: Position,
    pub seen: Pair<Px>,
    pub camera: Position,
    pub palettes: Palettes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inputs<'a> {
    pub play: FrameOfPlay<'a>,
    pub turn_ready: PassageWork,
    pub publishes: PassagePublication,
    pub sounds_sent: PassageSounds,
    pub timer_running: PassageTimer,
    pub doorway: Option<Arrival>,
    pub groups: [ColourGroup; PALETTE_SLOTS],
    pub music_reply: &'a MusicReply,
    pub room_music: &'a RoomMusic,
    pub contents: ContentsProgress,
    pub escape: EscapeContext,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "bool")]
pub enum PassageWork {
    Pending,
    Ready,
}

impl PassageWork {
    #[must_use]
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }

    #[must_use]
    pub const fn finishing(self) -> Finishing {
        match self {
            Self::Ready => Finishing::Finished,
            Self::Pending => Finishing::Overrun,
        }
    }
}

impl From<bool> for PassageWork {
    fn from(value: bool) -> Self {
        if value { Self::Ready } else { Self::Pending }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "bool")]
pub enum PassagePublication {
    Held,
    Publishes,
}

impl PassagePublication {
    #[must_use]
    pub const fn publishes(self) -> bool {
        matches!(self, Self::Publishes)
    }
}

impl From<bool> for PassagePublication {
    fn from(value: bool) -> Self {
        if value { Self::Publishes } else { Self::Held }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageSounds {
    Pending,
    Sent,
}

impl From<bool> for PassageSounds {
    fn from(value: bool) -> Self {
        if value { Self::Sent } else { Self::Pending }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageTimer {
    Dormant,
    Running,
}

impl From<bool> for PassageTimer {
    fn from(value: bool) -> Self {
        if value { Self::Running } else { Self::Dormant }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorActivity {
    Play,
    Passing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageLineEffects {
    Continue,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageMiniMap {
    Unchanged,
    TurnOn,
}

impl PassageMiniMap {
    #[must_use]
    pub const fn turns_on(self) -> bool {
        matches!(self, Self::TurnOn)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum Activity {
    Blocks,
    Drawn,
    Enemies,
    Projectiles,
    Tiles,
    Timer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageSoundPermission {
    Hold,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerSound {
    AtTheDoor,
    SpinAgain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideScreen {
    FrontAndSprites,
    Sprites,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finishing {
    Overrun,
    Finished,
    Restarts(SlideScreen),
}

impl Finishing {
    #[must_use]
    pub const fn after_shaft_publication(self, publication: Option<PassagePublication>) -> Self {
        match publication {
            Some(PassagePublication::Held) => Self::Overrun,
            Some(PassagePublication::Publishes) | None => self,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub passing: DoorActivity,
    pub runs: Set<Activity>,
    pub load: Option<DoorwayId>,
    pub lines_end: PassageLineEffects,
    pub music: Vec<MusicRequest>,
    pub sound_offer: Option<EffectOffer>,
    pub sound_permission: Option<PassageSoundPermission>,
    pub her_sound: Option<HerSound>,
    pub finishing: Finishing,
    pub minimap_on: PassageMiniMap,
    pub layer_2: Option<Pair<Fixed>>,
    pub contents: &'static [ContentsOpportunity],
    pub exposure: ExposureTurn,
    pub picture: PassagePicture,
    pub aligned_start: Option<Position>,
    pub shaft_departure: Option<ShaftDeparture>,
    pub back: Option<BackPreparation>,
}

impl Report {
    #[must_use]
    pub fn play() -> Self {
        Self::blank(DoorActivity::Play, Finishing::Finished)
    }

    pub(crate) fn of_passage() -> Self {
        Self::blank(DoorActivity::Passing, Finishing::Overrun)
    }

    fn blank(passing: DoorActivity, finishing: Finishing) -> Self {
        Self {
            passing,
            runs: Set::default(),
            load: None,
            lines_end: PassageLineEffects::Continue,
            music: Vec::new(),
            sound_offer: None,
            sound_permission: None,
            her_sound: None,
            finishing,
            minimap_on: PassageMiniMap::Unchanged,
            layer_2: None,
            contents: &[],
            exposure: ExposureTurn::Hold,
            picture: PassagePicture::FollowsDestination,
            aligned_start: None,
            shaft_departure: None,
            back: None,
        }
    }

    pub(crate) const fn slid(&mut self, service_view: Position) {
        self.exposure = ExposureTurn::Slide(ViewPosition(service_view));
    }

    pub(crate) const fn set_off(&mut self, aligned_start: Position, way: Heading) {
        let ExposureTurn::Slide(service) = self.exposure else {
            return;
        };
        let travel = match way {
            Heading::Left => Side::Left,
            Heading::Right => Side::Right,
            Heading::Down | Heading::Up => return,
        };
        self.exposure = ExposureTurn::Depart { service, travel };
        self.aligned_start = Some(aligned_start);
    }

    pub(crate) fn down_the_shaft(&mut self) {
        self.shaft_departure = self
            .aligned_start
            .map(|aligned_start| ShaftDeparture { aligned_start });
        self.back = self
            .exposure
            .service_view()
            .map(|service| BackPreparation::ShaftSlide(service.0));
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct AskedLoad {
    doorway: DoorwayId,
}

impl AskedLoad {
    pub const fn through(doorway: DoorwayId) -> Self {
        Self { doorway }
    }

    pub const fn doorway(&self) -> DoorwayId {
        self.doorway
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Exports {
    doors: Doors,
    pub scene: Scene,
    pub report: Report,
    asked_load: Option<AskedLoad>,
}

impl Exports {
    pub(crate) const fn of_step(
        doors: Doors,
        scene: Scene,
        report: Report,
        asked_load: Option<AskedLoad>,
    ) -> Self {
        Self {
            doors,
            scene,
            report,
            asked_load,
        }
    }

    #[must_use]
    pub const fn doors(&self) -> &Doors {
        &self.doors
    }

    #[must_use]
    pub fn into_parts(self) -> (Doors, Scene, Report) {
        (self.doors, self.scene, self.report)
    }

    pub(crate) fn asked_passage(&mut self) -> Option<(AskedLoad, &mut Passage)> {
        let Doors::Passing(passage) = &mut self.doors else {
            return None;
        };
        Some((self.asked_load.take()?, passage))
    }
}
