use render::Colour;
use types::program::clip;

use crate::warning::state::{
    WARNING_GLOW_LOOKS, WarningArtProgress, WarningPhase, WarningTypingProgress,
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
    pub glow_palettes: &'a [[Colour; 3]; WARNING_GLOW_LOOKS],
}

impl<T> WarningContent<'_, T> {
    #[must_use]
    pub fn accepts_phase(&self, phase: WarningPhase) -> bool {
        match phase {
            WarningPhase::SettingArt(progress) => {
                WarningArtProgress::new(progress.get(), self.schedule.len()).is_some()
            }
            WarningPhase::SubtitleWait { subtitle, english } => {
                self.subtitle.iter().any(|program| program.admits(subtitle))
                    && clip::admits(english, &self.english.cells)
            }
            WarningPhase::Typing(WarningTypingProgress::Running(english)) => {
                clip::admits(english, &self.english.cells)
            }
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(rest)) => {
                self.subtitle.is_some() && rest <= self.english.terminal_rest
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

const GLOW_SLOTS: [u8; 3] = [1, 2, 3];
const COPIED_SLOTS: [u8; 2] = [1, 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningTextWrite<'a> {
    pub palette: WarningPalette,
    pub cells: &'a [PositionedGlyph],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarningPictureUpdates<'a, T> {
    pub art: &'a [WarningArtUpdate<'a, T>],
    pub colours: Vec<WarningColourWrite>,
    pub(crate) words: Option<WarningTextWrite<'a>>,
    pub(crate) letter: Option<PositionedGlyph>,
}

impl<T> WarningPictureUpdates<'_, T> {
    pub(crate) const fn unchanged() -> Self {
        Self {
            art: &[],
            colours: Vec::new(),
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
        let pairs = [
            (WarningPalette::HeadingText, foreground.palette_zero),
            (WarningPalette::English, foreground.palette_one),
        ];
        for (palette, pair) in pairs {
            self.write_colours(palette, COPIED_SLOTS, [pair.slot_one, pair.slot_three]);
        }
    }

    pub(crate) fn glow_colours(&mut self, colours: [Colour; 3]) {
        self.write_colours(WarningPalette::HeadingText, GLOW_SLOTS, colours);
    }

    fn write_colours<const N: usize>(
        &mut self,
        palette: WarningPalette,
        slots: [u8; N],
        colours: [Colour; N],
    ) {
        self.colours
            .extend(
                slots
                    .into_iter()
                    .zip(colours)
                    .map(|(slot, colour)| WarningColourWrite {
                        palette,
                        slot,
                        colour,
                    }),
            );
    }
}
