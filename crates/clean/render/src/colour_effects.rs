use core::num;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use types::program::clip::{self, Clip};
use types::program::{At, Cursor, Frames, Program, Step, StepIndex};

use crate::{Colour, ColourBand, NoOwnerSet, OwnerSets, PALETTE_SLOTS, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ColourEffectRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BrokenContent {
    #[error("an effect has at least one sample")]
    NoSamples,
    #[error("an effect has at most 65535 samples")]
    TooManySamples,
    #[error("an effect ends or goes back to its first show")]
    InvalidEnding,
    #[error("every row before the ending is a show")]
    NonShowRow,
    #[error("a sample has at least one colour")]
    NoColours,
    #[error("a sample must fit its destination")]
    PastLastColour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourReplacementRefusal {
    MissingShow,
    WrongWidth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PaletteStart(u8);

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ColourEffect<Target = PaletteStart> {
    first_colour: Target,
    program: Program<Clip<Vec<Colour>>>,
}

#[derive(Deserialize)]
struct EffectDefinition {
    first_colour: u8,
    program: Program<Clip<Vec<Colour>>>,
}

impl<'de> Deserialize<'de> for ColourEffect {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let definition = EffectDefinition::deserialize(deserializer)?;
        Self::new(definition.first_colour, definition.program).map_err(serde::de::Error::custom)
    }
}

impl ColourEffect {
    pub fn new(
        first_colour: u8,
        program: Program<Clip<Vec<Colour>>>,
    ) -> Result<Self, BrokenContent> {
        Self::checked(
            PaletteStart(first_colour),
            PALETTE_SLOTS.strict_sub(usize::from(first_colour)),
            program,
        )
    }

    #[must_use]
    pub const fn first_colour(&self) -> u8 {
        let PaletteStart(first) = self.first_colour;
        first
    }
}

impl<Target> ColourEffect<Target> {
    fn checked(
        target: Target,
        remaining: usize,
        program: Program<Clip<Vec<Colour>>>,
    ) -> Result<Self, BrokenContent> {
        let (ending, shows) = program
            .steps()
            .split_last()
            .ok_or(BrokenContent::NoSamples)?;
        check_ending(ending)?;
        check_sample_count(shows)?;
        for step in shows {
            check_show(step, remaining)?;
        }
        Ok(Self {
            first_colour: target,
            program,
        })
    }

    #[must_use]
    pub const fn program(&self) -> &Program<Clip<Vec<Colour>>> {
        &self.program
    }

    #[must_use]
    pub fn can_admit(&self, cursor: Cursor) -> bool {
        clip::can_admit(cursor, self.program())
    }
}

impl<Target: Clone> ColourEffect<Target> {
    pub fn with_colours(
        &self,
        show: StepIndex,
        colours: &[Colour],
    ) -> Result<Self, ColourReplacementRefusal> {
        let mut definition = self.clone();
        let Some(Step::Show { shows, .. }) = definition.program.step_mut(show) else {
            return Err(ColourReplacementRefusal::MissingShow);
        };
        if shows.len() == colours.len() {
            shows.copy_from_slice(colours);
            Ok(definition)
        } else {
            Err(ColourReplacementRefusal::WrongWidth)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Stop,
    Repeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample<'a> {
    pub step: StepIndex,
    colours: &'a [Colour],
    target: ColourBand,
}

impl<'a> Sample<'a> {
    #[must_use]
    pub const fn colours(self) -> &'a [Colour] {
        self.colours
    }

    #[must_use]
    pub const fn target(self) -> ColourBand {
        self.target
    }

    pub fn lay(self, sets: &OwnerSets, palette: &mut Palette) -> Result<(), NoOwnerSet> {
        self.target.lay(sets, palette, self.colours)
    }
}

impl ColourEffect<ColourBand> {
    pub fn samples(
        target: ColourBand,
        samples: impl IntoIterator<Item = Vec<Colour>>,
        ending: Ending,
    ) -> Result<Self, BrokenContent> {
        let end = match ending {
            Ending::Stop => Step::End,
            Ending::Repeat => Step::Goto(StepIndex(0)),
        };
        let rows = samples
            .into_iter()
            .map(|colours| clip::show(colours, Frames::ONE))
            .chain([end]);
        Self::checked(target, target.width(), Program(rows.collect()))
    }

    #[must_use]
    pub fn sample(&self, step: StepIndex) -> Option<Sample<'_>> {
        let Step::Show { shows, .. } = self.program.step(step)? else {
            return None;
        };
        Some(Sample {
            step,
            colours: shows,
            target: self.first_colour,
        })
    }

    #[must_use]
    pub fn after(&self, shown: u16) -> Option<Sample<'_>> {
        let cursor = match shown.checked_sub(1) {
            None => clip::START,
            Some(index) => Cursor {
                at: At::On(StepIndex(usize::from(index))),
                ..clip::START
            },
        };
        let next = self.advance(cursor)?;
        let At::On(step) = next.at else {
            return None;
        };
        self.sample(step)
    }

    #[must_use]
    pub fn advance(&self, cursor: Cursor) -> Option<Cursor> {
        if !self.can_admit(cursor) {
            return None;
        }
        clip::run(cursor, self.program()).after
    }

    #[must_use]
    pub const fn sample_count(&self) -> usize {
        self.program.steps().len().strict_sub(1)
    }

    #[must_use]
    pub fn at_elapsed(&self, elapsed: u16) -> Option<StepIndex> {
        let (ending, shows) = self.program.steps().split_last()?;
        let step = usize::from(elapsed);
        if step < shows.len() {
            Some(StepIndex(step))
        } else if matches!(ending, Step::Goto(_)) {
            step.checked_rem(shows.len()).map(StepIndex)
        } else {
            None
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

impl Place {
    pub const fn run(&mut self, effect: RunningEffect) {
        *self = Self::Running(effect);
    }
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
