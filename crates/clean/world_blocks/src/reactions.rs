use enum_map::EnumMap;
use types::program::{self, Frames, Program};
use types::room_cell::{ReactsTo, StandInWay};
use types::serde::{Deserialize, Serialize};
use types::{Family, Look, Pair, Picture, Script};

use crate::drawing::Direction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocks;

impl program::Family for Blocks {
    type Shows = Vec<PatternLine>;
    type Hold = Frames;
    type Signal = SoundRequest;
    type Spawn = NoSpawn;
    type Own = OwnStep;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum NoSpawn {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum OwnStep {
    Regrow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct Reaction {
    pub family: Family,
    pub whole_look: Option<Picture>,
    pub first_wait: Frames,
    pub scripts: EnumMap<Script, Program<Blocks>>,
}

impl Reaction {
    #[must_use]
    pub const fn first_wait_of(&self, script: Script) -> Frames {
        match script {
            Script::Revealed => Frames::ONE,
            Script::Broken | Script::Touched => self.first_wait,
        }
    }

    #[must_use]
    pub fn regrows(&self, script: Script) -> bool {
        self.scripts[script]
            .0
            .contains(&program::Step::Family(OwnStep::Regrow))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct SoundRequest {
    pub sound: String,
    pub queue_limit: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PatternLine {
    pub offset: Pair<i16>,
    pub direction: Direction,
    pub cells: Vec<PatternCell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PatternCell {
    pub becomes: Becomes,
    pub look: Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum Becomes {
    Air,
    Block(ReactsTo),
    StandIn(StandInWay),
}
