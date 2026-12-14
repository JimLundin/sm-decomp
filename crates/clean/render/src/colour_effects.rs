use core::{fmt, iter, num};
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Colour, PALETTE_SLOTS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ColourEffectRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectEnd {
    Ends,
    StartsOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenContent {
    NoSamples,
    TooManySamples,
    NoColours,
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SampleFields")]
pub struct ColourSample {
    duration: num::NonZeroU16,
    colours: Vec<Colour>,
}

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
    pub fn new(duration: num::NonZeroU16, colours: Vec<Colour>) -> Result<Self, BrokenContent> {
        if colours.is_empty() {
            Err(BrokenContent::NoColours)
        } else if colours.len() > PALETTE_SLOTS {
            Err(BrokenContent::PastTheLastColour)
        } else {
            Ok(Self { duration, colours })
        }
    }

    #[must_use]
    pub const fn duration(&self) -> num::NonZeroU16 {
        self.duration
    }

    #[must_use]
    pub fn colours(&self) -> &[Colour] {
        &self.colours
    }

    fn fits_from(&self, first_colour: u8) -> bool {
        let Some(end) = usize::from(first_colour).checked_add(self.colours.len()) else {
            return false;
        };
        end <= PALETTE_SLOTS
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EffectFields", into = "EffectFields")]
pub struct ColourEffect {
    first_colour: u8,
    first_sample: ColourSample,
    later_samples: Vec<ColourSample>,
    end: EffectEnd,
}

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
        let Some(first_sample) = samples.next() else {
            return Err(BrokenContent::NoSamples);
        };
        Ok(Self {
            first_colour,
            first_sample,
            later_samples: samples.collect(),
            end,
        })
    }

    #[must_use]
    pub const fn first_colour(&self) -> u8 {
        self.first_colour
    }

    #[must_use]
    pub const fn end(&self) -> EffectEnd {
        self.end
    }

    #[must_use]
    pub const fn first_sample(&self) -> &ColourSample {
        &self.first_sample
    }

    #[must_use]
    pub fn sample_after(&self, shown: u16) -> Option<&ColourSample> {
        let Some(later) = shown.checked_sub(1) else {
            return Some(&self.first_sample);
        };
        self.later_samples.get(usize::from(later))
    }

    pub fn samples(&self) -> impl Iterator<Item = &ColourSample> {
        iter::once(&self.first_sample).chain(&self.later_samples)
    }
}

pub type EffectContent = BTreeMap<ColourEffectRef, ColourEffect>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningEffect {
    pub effect: ColourEffectRef,
    pub samples_shown: u16,
    pub frames_left: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Free,
    Running(RunningEffect),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourEffectsState {
    pub places: Vec<Place>,
}

impl ColourEffectsState {
    #[must_use]
    pub fn all_free(places: num::NonZeroU8) -> Self {
        Self {
            places: vec![Place::Free; usize::from(places.get())],
        }
    }
}
