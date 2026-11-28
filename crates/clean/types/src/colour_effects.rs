//! Colour effects: runs of a palette's colours changed through timed samples, as imported, and
//! the places that hold the running ones from one finished frame to the next, saved and restored
//! whole.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Colour;
use crate::zebes::ColourEffectRef;

/// What an effect does once its last sample's duration has passed (Spec: `AfterTheLastSample`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectEnd {
    /// The effect stops after its last sample and frees its place; its last colours stay.
    Ends,
    /// The first sample follows the last.
    StartsOver,
}

/// How many finished frames a sample shows: 1..65535.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct SampleDuration(u16);

impl SampleDuration {
    /// The duration of this many finished frames, if it is at least 1.
    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames == 0 {
            None
        } else {
            Some(Self(frames))
        }
    }

    /// Its finished frames.
    #[must_use]
    pub const fn frames(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for SampleDuration {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a sample shows for at least one finished frame")
    }
}

impl From<SampleDuration> for u16 {
    fn from(duration: SampleDuration) -> Self {
        duration.frames()
    }
}

/// One timed step of an effect: colours written to consecutive palette numbers from the
/// effect's first colour, held for a number of finished frames before the next sample is due.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourSample {
    /// How many finished frames the sample shows.
    pub duration: SampleDuration,
    /// Its colours, the first written at the effect's first colour. The importer checks the
    /// list is nonempty and fits within the palette.
    pub colours: Vec<Colour>,
}

/// An imported colour effect: where its colours go, its samples in the order they show and
/// what follows the last. The importer checks it holds at least one sample.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourEffect {
    /// The palette number each sample's first colour is written to.
    pub first_colour: u8,
    /// The samples, in the order they show.
    pub samples: Vec<ColourSample>,
    /// What follows the last sample.
    pub end: EffectEnd,
}

/// Every colour effect the importer supplies, by the reference a request names it with.
pub type EffectContent = BTreeMap<ColourEffectRef, ColourEffect>;

/// An effect running in a place: which one, and how far through its samples it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningEffect {
    /// The effect it plays.
    pub effect: ColourEffectRef,
    /// Samples shown since it started or last started over: 0 up to its number of samples.
    /// 0 means it has started and had no finished frame yet.
    pub samples_shown: usize,
    /// Finished frames the sample it last showed still holds before the next is due, below
    /// that sample's duration (0 while no sample has shown).
    pub frames_held: u16,
}

/// One of the places effects run in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// No effect runs here; a start may take it.
    Free,
    /// An effect runs here.
    Running(RunningEffect),
}

/// Everything the colour effects remember from one finished frame to the next: the places.
///
/// Place 1, the first, advances first; places past the list's end are free. A caller may build
/// it with any places and read each back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourEffectsState {
    /// The places, place 1 first.
    pub places: Vec<Place>,
}

impl ColourEffectsState {
    /// Every place free: no effect running, as after a stop.
    #[must_use]
    pub const fn all_free() -> Self {
        Self { places: Vec::new() }
    }
}
