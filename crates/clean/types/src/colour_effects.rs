//! Colour effects: runs of colours changed through timed samples, as imported, and
//! the places that hold the running ones from one finished frame to the next, saved and restored
//! whole.

use core::{fmt, iter, num};
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Colour, PALETTE_SLOTS};

/// Names one colour effect of the imported content. A request to start an effect names it by
/// this reference, and a running effect keeps it to find its colours and timing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ColourEffectRef(pub u16);

/// What an effect does once its last sample's duration has passed (Spec: `AfterTheLastSample`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectEnd {
    /// The effect stops after its last sample and frees its place; its last colours stay.
    Ends,
    /// The first sample follows the last.
    StartsOver,
}

/// Which bound of an effect's content a sample or an effect would break, so it can't be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenContent {
    /// An effect has no samples.
    NoSamples,
    /// An effect has more than 65535 samples.
    TooManySamples,
    /// A sample has no colours.
    NoColours,
    /// A sample's colours run past the screen's 256th colour.
    PastTheLastColour,
}

impl fmt::Display for BrokenContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoSamples => "an effect has at least one sample",
            Self::TooManySamples => "an effect has at most 65535 samples",
            Self::NoColours => "a sample has at least one colour",
            Self::PastTheLastColour => "a sample's colours end at or before the 256th colour",
        })
    }
}

/// One timed step of an effect: colours written to consecutive palette numbers from the
/// effect's first colour, held for a number of finished frames before the next sample is due.
///
/// It holds at least one colour, and no more than the screen has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SampleFields")]
pub struct ColourSample {
    duration: num::NonZeroU16,
    colours: Vec<Colour>,
}

/// A sample as written, before its bounds are checked.
#[derive(Deserialize)]
struct SampleFields {
    duration: num::NonZeroU16,
    colours: Vec<Colour>,
}

impl TryFrom<SampleFields> for ColourSample {
    type Error = BrokenContent;

    fn try_from(fields: SampleFields) -> Result<Self, Self::Error> {
        Self::new(fields.duration, fields.colours)
    }
}

impl ColourSample {
    /// A sample showing `colours` for `duration` finished frames.
    ///
    /// # Errors
    ///
    /// `NoColours` when `colours` is empty, `PastTheLastColour` when it holds more colours than
    /// the screen has.
    pub fn new(duration: num::NonZeroU16, colours: Vec<Colour>) -> Result<Self, BrokenContent> {
        if colours.is_empty() {
            Err(BrokenContent::NoColours)
        } else if colours.len() > PALETTE_SLOTS {
            Err(BrokenContent::PastTheLastColour)
        } else {
            Ok(Self { duration, colours })
        }
    }

    /// How many finished frames the sample shows.
    #[must_use]
    pub const fn duration(&self) -> num::NonZeroU16 {
        self.duration
    }

    /// Its colours, the first written at the effect's first colour.
    #[must_use]
    pub fn colours(&self) -> &[Colour] {
        &self.colours
    }

    /// Whether its colours, written from `first_colour` on, end at or before the screen's last.
    fn fits_from(&self, first_colour: u8) -> bool {
        usize::from(first_colour)
            .checked_add(self.colours.len())
            .is_some_and(|end| end <= PALETTE_SLOTS)
    }
}

/// An imported colour effect: where its colours go, its samples in the order they show and
/// what follows the last.
///
/// It holds at least one sample and at most 65535, and every sample's colours fit on the screen
/// from its first colour on, so playing it always writes every colour a sample holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EffectFields", into = "EffectFields")]
pub struct ColourEffect {
    first_colour: u8,
    first_sample: ColourSample,
    later_samples: Vec<ColourSample>,
    end: EffectEnd,
}

/// An effect as written, before its bounds are checked.
#[derive(Serialize, Deserialize)]
struct EffectFields {
    first_colour: u8,
    samples: Vec<ColourSample>,
    end: EffectEnd,
}

impl TryFrom<EffectFields> for ColourEffect {
    type Error = BrokenContent;

    fn try_from(fields: EffectFields) -> Result<Self, Self::Error> {
        Self::new(fields.first_colour, fields.samples, fields.end)
    }
}

impl From<ColourEffect> for EffectFields {
    fn from(effect: ColourEffect) -> Self {
        Self {
            first_colour: effect.first_colour,
            samples: iter::once(effect.first_sample)
                .chain(effect.later_samples)
                .collect(),
            end: effect.end,
        }
    }
}

impl ColourEffect {
    /// An effect writing `samples`, in order, from palette number `first_colour` on, followed by
    /// `end` after the last.
    ///
    /// # Errors
    ///
    /// `NoSamples` or `TooManySamples` when it has no samples or more than 65535,
    /// `PastTheLastColour` when a sample's colours run past the screen's 256th colour.
    pub fn new(
        first_colour: u8,
        samples: Vec<ColourSample>,
        end: EffectEnd,
    ) -> Result<Self, BrokenContent> {
        if u16::try_from(samples.len()).is_err() {
            return Err(BrokenContent::TooManySamples);
        }
        if !samples.iter().all(|sample| sample.fits_from(first_colour)) {
            return Err(BrokenContent::PastTheLastColour);
        }
        let mut samples = samples.into_iter();
        let first_sample = samples.next().ok_or(BrokenContent::NoSamples)?;
        Ok(Self {
            first_colour,
            first_sample,
            later_samples: samples.collect(),
            end,
        })
    }

    /// The palette number each sample's first colour is written to.
    #[must_use]
    pub const fn first_colour(&self) -> u8 {
        self.first_colour
    }

    /// What follows the last sample.
    #[must_use]
    pub const fn end(&self) -> EffectEnd {
        self.end
    }

    /// The sample that shows first, and again when the effect starts over.
    #[must_use]
    pub const fn first_sample(&self) -> &ColourSample {
        &self.first_sample
    }

    /// The sample that shows after `shown` samples, the first being 0; none once every sample
    /// has shown.
    #[must_use]
    pub fn sample_after(&self, shown: u16) -> Option<&ColourSample> {
        shown
            .checked_sub(1)
            .map_or(Some(&self.first_sample), |later| {
                self.later_samples.get(usize::from(later))
            })
    }

    /// The samples, in the order they show.
    pub fn samples(&self) -> impl Iterator<Item = &ColourSample> {
        iter::once(&self.first_sample).chain(&self.later_samples)
    }
}

/// Every colour effect the importer supplies, by the reference a request names it with.
pub type EffectContent = BTreeMap<ColourEffectRef, ColourEffect>;

/// An effect running in a place: which one, and how far through its samples it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningEffect {
    /// The effect it plays.
    pub effect: ColourEffectRef,
    /// Samples shown since it started or last started over: 0 up to its number of samples.
    /// With `n` shown, sample `n + 1` shows next; once `n` is its number of samples, it ends or
    /// starts over next. 0 means it has started and had no finished frame yet.
    pub samples_shown: u16,
    /// Finished frames left before the next sample, or the effect's end, is due: it counts down
    /// from the duration of the sample it last showed minus 1, and at 0 the next is due on the
    /// next finished frame (0 while no sample has shown).
    pub frames_left: u16,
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
/// It holds exactly the rules' number of places, in order, each free or running; place 1, the
/// first, advances first. A caller may build it with any places and read each back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourEffectsState {
    /// The places, place 1 first.
    pub places: Vec<Place>,
}

impl ColourEffectsState {
    /// This many places, every one free: no effect running, as after a stop.
    #[must_use]
    pub fn all_free(places: num::NonZeroU8) -> Self {
        Self {
            places: vec![Place::Free; usize::from(places.get())],
        }
    }
}
