//! Reactions and their scripts: the imported assets (spec §2). What a script shows, for how long
//! and with which sound is game content; the model only runs it.
//!
//! A script is a program of the shared kind (`types::program`) of the blocks' family (`Blocks`):
//! a show of a pattern held for its frames, a signal that asks for a sound, the family's own
//! `Regrow` step, and an end. The model takes any hold of 1 to 65,535 frames; 1 to 32,767 is the
//! bound of the blocks' content, which the model doesn't keep.

use enum_map::EnumMap;
use types::program::{self, Frames, Program};
use types::room_cell::{ReactsTo, StandInWay};
use types::serde::{Deserialize, Serialize};
use types::{Family, Look, Pair, Picture, Script};

use crate::drawing::Direction;

/// The blocks' family of programs (spec §2).
///
/// A show is a pattern, held for its frames as they are; a signal is a sound asked for; there is
/// no spawn; and growing back is the family's own step. It holds nothing; it saves and loads only
/// so that its programs do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct Blocks;

impl program::Family for Blocks {
    type Show = Vec<PatternLine>;
    type Hold = Frames;
    type Signal = SoundRequest;
    type Spawn = NoSpawn;
    type Own = OwnStep;
}

/// The blocks have no spawn: no value of this exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum NoSpawn {}

/// The blocks' own step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum OwnStep {
    /// `Regrowing`: the cell grows back as it was, with the whole look; its owner answers a hold
    /// of one frame.
    Regrow,
}

/// A reaction: what a reacting cell does, as the game's content gives it (spec §2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct Reaction {
    /// Which rules start it: the only part of a reaction the code decides on.
    pub family: Family,
    /// The picture it shows when whole, never flipped, which its start gives the cell and growing
    /// back restores; none for the shot blocks that keep their own look.
    pub whole_look: Option<Picture>,
    /// The frames from a start of its `broken` or `touched` script to its first step.
    pub first_wait: Frames,
    /// Its scripts; one it doesn't have is empty.
    pub scripts: EnumMap<Script, Program<Blocks>>,
}

impl Reaction {
    /// The frames from a start of `script` to its first step: a `revealed` script's start always
    /// waits 1, the others the reaction's first wait (spec §2).
    #[must_use]
    pub const fn first_wait_of(&self, script: Script) -> Frames {
        match script {
            Script::Revealed => Frames::ONE,
            Script::Broken | Script::Touched => self.first_wait,
        }
    }

    /// `Regrowing`: whether `script` has a `Regrow` step, so that a reaction running it keeps
    /// what it grows back as for as long as it runs.
    #[must_use]
    pub fn regrows(&self, script: Script) -> bool {
        self.scripts[script]
            .0
            .contains(&program::Step::Family(OwnStep::Regrow))
    }
}

/// A sound a script asks for (`Sounds`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct SoundRequest {
    /// The sound, by the importer's name for it.
    pub sound: String,
    /// Its queue limit, a count, which the audio domain reads.
    pub queue_limit: u16,
}

/// One line of a show's pattern: a row of cells rightward or a column downward from its first cell.
///
/// How a pattern splits into lines matters only to what reaches the screen (`LinesInView`,
/// `OutOfViewEndsTheDraw`), never to the cells' kinds (`PatternCells`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PatternLine {
    /// Where its first cell is from the reaction's cell; `(0, 0)` is the cell itself.
    pub offset: Pair<i16>,
    /// Its way from there.
    pub direction: Direction,
    /// Its cells, first cell first.
    pub cells: Vec<PatternCell>,
}

/// One cell of a pattern's line: what it becomes and the look it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PatternCell {
    /// What the cell becomes.
    pub becomes: Becomes,
    /// The look it takes.
    pub look: Look,
}

/// What a pattern cell becomes (spec §2, `PatternCells`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum Becomes {
    /// Air.
    Air,
    /// The reacting block of this kind, `BombBlock`, `ShotBlock` or `TouchBlock`, whatever it
    /// was (reacting air included), its mark unchanged.
    Block(ReactsTo),
    /// A stand-in, `StandInAcross` or `StandInDown`, reaching as its mark says.
    StandIn(StandInWay),
}
