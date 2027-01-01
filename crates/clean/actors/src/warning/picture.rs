use render::colour_effects::{BrokenContent, ColourEffect, Ending, Sample};
use render::{ActorOwner, Colour, ColourBand, ColourOwner};
use types::program::{At, clip};

use crate::warning::state::{
    WARNING_GLOW_LOOKS, WarningArtProgress, WarningPhase, WarningState, WarningTypingProgress,
};
pub use crate::warning::text::PositionedGlyph;
use crate::warning::text::{WarningEnglishProgram, WarningSubtitle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningSheet {
    Sprites,
    Foreground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningArtUpdate<'a, T> {
    pub sheet: WarningSheet,
    pub first_tile: usize,
    pub tiles: &'a [T],
}

pub struct WarningContent<'a, T> {
    pub schedule: &'a [&'a [WarningArtUpdate<'a, T>]],
    pub heading: &'a [PositionedGlyph],
    pub subtitle: Option<&'a WarningSubtitle>,
    pub english: &'a WarningEnglishProgram,
    pub glow: &'a ColourEffect<ColourBand>,
}

pub fn heading_glow(
    owner: ActorOwner,
    looks: &[[Colour; 3]; WARNING_GLOW_LOOKS],
) -> Result<ColourEffect<ColourBand>, BrokenContent> {
    ColourEffect::samples(
        ColourBand::visible(ColourOwner::Actor(owner)),
        looks.iter().map(|row| row.to_vec()),
        Ending::Repeat,
    )
}

impl<T> WarningContent<'_, T> {
    #[must_use]
    pub fn can_accept(&self, state: WarningState) -> bool {
        matches!(state.glow.at, At::On(_))
            && self.glow.can_admit(state.glow)
            && self.can_accept_phase(state.phase)
    }

    #[must_use]
    pub fn can_accept_phase(&self, phase: WarningPhase) -> bool {
        match phase {
            WarningPhase::SettingArt(progress) => {
                WarningArtProgress::new(progress.get(), self.schedule.len()).is_some()
            }
            WarningPhase::SubtitleWait { subtitle, english } => {
                self.subtitle
                    .iter()
                    .any(|program| program.can_resume(subtitle))
                    && clip::can_admit(english, self.english.cells())
            }
            WarningPhase::Typing(WarningTypingProgress::Running(english)) => {
                clip::can_admit(english, self.english.cells())
            }
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(rest)) => {
                self.subtitle.is_some() && rest <= self.english.terminal_rest()
            }
            WarningPhase::WarningReady
            | WarningPhase::Heading(_)
            | WarningPhase::EscapeReady
            | WarningPhase::Escape => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningColourPair {
    pub slot_one: Colour,
    pub slot_three: Colour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningForeground {
    pub palette_zero: WarningColourPair,
    pub palette_one: WarningColourPair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningPalette {
    English,
    HeadingText,
    Japanese,
}

impl WarningPalette {
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::English => 5,
            Self::HeadingText => 6,
            Self::Japanese => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningColourWrite {
    pub palette: WarningPalette,
    pub slot: u8,
    pub colour: Colour,
}

const COPIED_SLOTS: [u8; 2] = [1, 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningTextWrite<'a> {
    pub palette: WarningPalette,
    pub cells: &'a [PositionedGlyph],
}

#[derive(Debug, PartialEq, Eq)]
pub struct WarningPictureUpdates<'a, T> {
    pub art: &'a [WarningArtUpdate<'a, T>],
    pub colours: Vec<WarningColourWrite>,
    pub glow: Option<Sample<'a>>,
    pub(crate) words: Option<WarningTextWrite<'a>>,
    pub(crate) letter: Option<PositionedGlyph>,
}

impl<'a, T> WarningPictureUpdates<'a, T> {
    pub(crate) const fn show_glow(&mut self, sample: Sample<'a>) {
        self.glow = Some(sample);
    }

    pub(crate) const fn show_letter(&mut self, glyph: PositionedGlyph) {
        self.letter = Some(glyph);
    }

    pub(crate) const fn show_art(&mut self, batch: &'a [WarningArtUpdate<'a, T>]) {
        self.art = batch;
    }

    pub(crate) const fn write_words(&mut self, words: WarningTextWrite<'a>) {
        self.words = Some(words);
    }

    pub(crate) const fn unchanged() -> Self {
        Self {
            art: &[],
            colours: Vec::new(),
            glow: None,
            words: None,
            letter: None,
        }
    }

    pub fn text(&self) -> impl Iterator<Item = WarningTextWrite<'_>> {
        self.words
            .into_iter()
            .chain(self.letter.iter().map(|letter| WarningTextWrite {
                palette: WarningPalette::English,
                cells: core::slice::from_ref(letter),
            }))
    }

    pub(crate) fn copy_colours(&mut self, foreground: WarningForeground) {
        self.copy_palette(WarningPalette::HeadingText, foreground.palette_zero);
        self.copy_palette(WarningPalette::English, foreground.palette_one);
    }

    fn copy_palette(&mut self, palette: WarningPalette, pair: WarningColourPair) {
        let [first, third] = COPIED_SLOTS;
        self.colours.extend([
            WarningColourWrite {
                palette,
                slot: first,
                colour: pair.slot_one,
            },
            WarningColourWrite {
                palette,
                slot: third,
                colour: pair.slot_three,
            },
        ]);
    }
}
