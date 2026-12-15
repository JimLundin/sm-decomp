use enum_map::Enum;
use render::{PALETTE_SLOTS, Palettes};
use sound::{MusicReply, MusicRequest};
use types::{DoorwayId, Fixed, Pair, Position, Px, Set};

use crate::doors::colours::ColourGroup;
use crate::doors::contents::{ContentsOpportunity, ContentsProgress};
use crate::doors::music::RoomMusic;
use crate::doors::passage::{Arrival, Doors, Passage};
use crate::doors::touch::FrameOfPlay;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub her: Position,
    pub seen: Pair<Px>,
    pub camera: Position,
    pub palettes: Palettes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one answer of its own domain, as the spec lists the inputs"
)]
pub struct Inputs<'a> {
    pub play: FrameOfPlay<'a>,
    pub turn_ready: bool,
    pub publishes: bool,
    pub sounds_sent: bool,
    pub timer_running: bool,
    pub doorway: Option<Arrival>,
    pub groups: [ColourGroup; PALETTE_SLOTS],
    pub music_reply: &'a MusicReply,
    pub room_music: &'a RoomMusic,
    pub contents: ContentsProgress,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum RoomSound {
    Held,
    LetThrough,
    Silence,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub passing: bool,
    pub runs: Set<Activity>,
    pub load: Option<DoorwayId>,
    pub lines_end: bool,
    pub music: Vec<MusicRequest>,
    pub room_sounds: Set<RoomSound>,
    pub her_sound: Option<HerSound>,
    pub finishing: Finishing,
    pub minimap_on: bool,
    pub layer_2: Option<Pair<Fixed>>,
    pub contents: &'static [ContentsOpportunity],
}

impl Report {
    #[must_use]
    pub fn play() -> Self {
        Self::blank(false, Finishing::Finished)
    }

    pub(crate) fn of_passage() -> Self {
        Self::blank(true, Finishing::Overrun)
    }

    fn blank(passing: bool, finishing: Finishing) -> Self {
        Self {
            passing,
            runs: Set::default(),
            load: None,
            lines_end: false,
            music: Vec::new(),
            room_sounds: Set::default(),
            her_sound: None,
            finishing,
            minimap_on: false,
            layer_2: None,
            contents: &[],
        }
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
