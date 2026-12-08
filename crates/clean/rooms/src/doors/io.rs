use enum_map::Enum;
use render::{PALETTE_SLOTS, Palettes};
use serde::{Deserialize, Serialize};
use types::{DoorwayId, Fixed, Pair, Position, Px, Set};

use crate::doors::colours::ColourGroup;
use crate::doors::passage::{Arrival, Doors};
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
    pub music_ready: bool,
    pub timer_running: bool,
    pub doorway: Option<Arrival>,
    pub groups: [ColourGroup; PALETTE_SLOTS],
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomCall {
    LeaveRoom,
    DrawTopRow,
    BuildRoom(DoorwayId),
    FetchTiles,
    FetchContents,
    AnimateTiles,
    PlayMusic,
    ReadLiquid,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub passing: bool,
    pub runs: Set<Activity>,
    pub call: Option<RoomCall>,
    pub room_sounds: Set<RoomSound>,
    pub her_sound: Option<HerSound>,
    pub finishing: Finishing,
    pub minimap_on: bool,
    pub layer_2: Option<Pair<Fixed>>,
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
            call: None,
            room_sounds: Set::default(),
            her_sound: None,
            finishing,
            minimap_on: false,
            layer_2: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exports {
    pub doors: Doors,
    pub scene: Scene,
    pub report: Report,
}
