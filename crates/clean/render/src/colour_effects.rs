use core::{fmt, num};
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use types::program::clip::{self, Clip};
use types::program::{Cursor, Program, Step, StepIndex};

use crate::{Colour, PALETTE_SLOTS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ColourEffectRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenContent {
    NoSamples,
    TooManySamples,
    InvalidEnding,
    NonShowRow,
    NoColours,
    PastLastColour,
}

impl fmt::Display for BrokenContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoSamples => "an effect has at least one sample",
            Self::TooManySamples => "an effect has at most 65535 samples",
            Self::InvalidEnding => "an effect ends or goes back to its first show",
            Self::NonShowRow => "every row before the ending is a show",
            Self::NoColours => "a sample has at least one colour",
            Self::PastLastColour => "a sample's colours end at or before the 256th colour",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourReplacementRefusal {
    MissingShow,
    WrongWidth,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EffectDefinition")]
pub struct ColourEffect(EffectDefinition);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ColourEffect")]
struct EffectDefinition {
    first_colour: u8,
    program: Program<Clip<Vec<Colour>>>,
}

impl TryFrom<EffectDefinition> for ColourEffect {
    type Error = BrokenContent;

    fn try_from(definition: EffectDefinition) -> Result<Self, Self::Error> {
        Self::new(definition.first_colour, definition.program)
    }
}

impl ColourEffect {
    pub fn new(
        first_colour: u8,
        program: Program<Clip<Vec<Colour>>>,
    ) -> Result<Self, BrokenContent> {
        let (ending, shows) = program
            .steps()
            .split_last()
            .ok_or(BrokenContent::NoSamples)?;
        check_ending(ending)?;
        check_sample_count(shows)?;
        let remaining = PALETTE_SLOTS.saturating_sub(usize::from(first_colour));
        for step in shows {
            check_show(step, remaining)?;
        }
        Ok(Self(EffectDefinition {
            first_colour,
            program,
        }))
    }

    #[must_use]
    pub const fn first_colour(&self) -> u8 {
        self.0.first_colour
    }

    #[must_use]
    pub const fn program(&self) -> &Program<Clip<Vec<Colour>>> {
        &self.0.program
    }

    #[must_use]
    pub fn can_admit(&self, cursor: Cursor) -> bool {
        clip::can_admit(cursor, self.program())
    }

    pub fn with_colours(
        &self,
        show: StepIndex,
        colours: &[Colour],
    ) -> Result<Self, ColourReplacementRefusal> {
        let mut definition = self.0.clone();
        let Some(Step::Show { shows, .. }) = definition.program.step_mut(show) else {
            return Err(ColourReplacementRefusal::MissingShow);
        };
        if shows.len() == colours.len() {
            shows.copy_from_slice(colours);
            Ok(Self(definition))
        } else {
            Err(ColourReplacementRefusal::WrongWidth)
        }
    }
}

const fn check_ending(ending: &Step<Clip<Vec<Colour>>>) -> Result<(), BrokenContent> {
    if matches!(ending, Step::End | Step::Goto(StepIndex(0))) {
        Ok(())
    } else {
        Err(BrokenContent::InvalidEnding)
    }
}

fn check_sample_count(shows: &[Step<Clip<Vec<Colour>>>]) -> Result<(), BrokenContent> {
    if shows.is_empty() {
        Err(BrokenContent::NoSamples)
    } else {
        match u16::try_from(shows.len()) {
            Ok(_) => Ok(()),
            Err(_) => Err(BrokenContent::TooManySamples),
        }
    }
}

const fn check_show(step: &Step<Clip<Vec<Colour>>>, available: usize) -> Result<(), BrokenContent> {
    let Step::Show { shows: colours, .. } = step else {
        return Err(BrokenContent::NonShowRow);
    };

    match colours.len() {
        0 => Err(BrokenContent::NoColours),
        width if width > available => Err(BrokenContent::PastLastColour),
        _ => Ok(()),
    }
}

pub type EffectContent = BTreeMap<ColourEffectRef, ColourEffect>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningEffect {
    pub effect: ColourEffectRef,
    pub cursor: Cursor,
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
            places: std::iter::repeat_n(Place::Free, usize::from(places.get())).collect(),
        }
    }
}
