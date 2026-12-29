use enum_map::{Enum, EnumMap};
use render::budget::{Draw, Pieces};
use render::sprite::SpriteColourRow;
use types::{Pair, bounded::Bounded, bounded_quantity};

use crate::countdown::{CountdownPicture, PicturePlace, TimeLeft};

const DECIMAL: u32 = 10;
const MOST_PIECES: Pieces = Pieces(u16::MAX);

bounded_quantity! {
    pub struct Digit(Bounded<u8, 0, 9>) as u8;
}

impl Digit {
    const ZERO: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn value(self) -> u8 {
        self.get()
    }

    fn units(number: u32) -> Self {
        let [units, ..] = (number % DECIMAL).to_le_bytes();
        Self::from_usize(usize::from(units))
    }
}

impl Enum for Digit {
    type Array<V> = [V; Self::COUNT];

    fn from_usize(value: usize) -> Self {
        u8::try_from(value % Self::COUNT)
            .ok()
            .and_then(Self::new)
            .unwrap_or(Self::ZERO)
    }

    fn into_usize(self) -> usize {
        usize::from(self.get())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum Figure {
    Time,
    Digit(Digit),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigurePieces {
    pub time: Pieces,
    pub digits: EnumMap<Digit, Pieces>,
}

impl FigurePieces {
    #[must_use]
    pub fn of(&self, figure: Figure) -> Pieces {
        match figure {
            Figure::Time => self.time,
            Figure::Digit(digit) => self.digits[digit],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedFigure {
    pub figure: Figure,
    pub at: Pair<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteColourSet(SpriteColourRow);

impl SpriteColourSet {
    #[must_use]
    pub const fn number(self) -> u8 {
        self.0.get()
    }

    #[must_use]
    pub const fn row(self) -> SpriteColourRow {
        self.0
    }
}

const COUNTDOWN_ROW: u16 = 5;

pub const COUNTDOWN_COLOURS: SpriteColourSet =
    SpriteColourSet(SpriteColourRow::of::<COUNTDOWN_ROW>());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimePart {
    Minutes,
    Seconds,
    Hundredths,
}

impl TimePart {
    const fn of(self, time: TimeLeft) -> u32 {
        let [minutes, seconds, hundredths] = time.shown();
        match self {
            Self::Minutes => minutes,
            Self::Seconds => seconds,
            Self::Hundredths => hundredths,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    Word,
    Tens(TimePart),
    Units(TimePart),
}

impl Shows {
    fn figure(self, time: TimeLeft) -> Figure {
        match self {
            Self::Word => Figure::Time,
            Self::Tens(part) => Figure::Digit(Digit::units(part.of(time) / DECIMAL)),
            Self::Units(part) => Figure::Digit(Digit::units(part.of(time))),
        }
    }
}

pub const FIGURES: usize = 7;

#[derive(Clone, Copy)]
struct GlyphPlacement {
    shows: Shows,
    across: i16,
}

const ROW: [GlyphPlacement; FIGURES] = [
    GlyphPlacement {
        shows: Shows::Word,
        across: 0,
    },
    GlyphPlacement {
        shows: Shows::Tens(TimePart::Minutes),
        across: -28,
    },
    GlyphPlacement {
        shows: Shows::Units(TimePart::Minutes),
        across: -20,
    },
    GlyphPlacement {
        shows: Shows::Tens(TimePart::Seconds),
        across: -4,
    },
    GlyphPlacement {
        shows: Shows::Units(TimePart::Seconds),
        across: 4,
    },
    GlyphPlacement {
        shows: Shows::Tens(TimePart::Hundredths),
        across: 20,
    },
    GlyphPlacement {
        shows: Shows::Units(TimePart::Hundredths),
        across: 28,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountdownFigures {
    pub figures: [PlacedFigure; FIGURES],
    pub colours: SpriteColourSet,
    pub draw: Draw,
}

impl CountdownPicture {
    #[must_use]
    pub fn layout(self, pieces: &FigurePieces) -> Option<CountdownFigures> {
        match self {
            Self::Absent | Self::Kept => None,
            Self::Shown { place, time } => Some(laid_out(place, time, pieces)),
        }
    }
}

fn laid_out(place: PicturePlace, time: TimeLeft, pieces: &FigurePieces) -> CountdownFigures {
    let figures = placed_figures(place, time);
    let count = total_pieces(&figures, pieces).unwrap_or(MOST_PIECES);
    CountdownFigures {
        figures,
        colours: COUNTDOWN_COLOURS,
        draw: Draw::Capped(count),
    }
}

pub(crate) fn placed_figures(place: PicturePlace, time: TimeLeft) -> [PlacedFigure; FIGURES] {
    let Pair { x, y } = place.pixels();
    ROW.map(|GlyphPlacement { shows, across }| PlacedFigure {
        figure: shows.figure(time),
        at: Pair {
            x: x.saturating_add_signed(across),
            y,
        },
    })
}

pub(crate) fn total_pieces(
    figures: &[PlacedFigure; FIGURES],
    pieces: &FigurePieces,
) -> Option<Pieces> {
    figures
        .iter()
        .map(|placed| pieces.of(placed.figure))
        .try_fold(0_u16, with_pieces)
        .map(Pieces)
}

const fn with_pieces(total: u16, Pieces(count): Pieces) -> Option<u16> {
    total.checked_add(count)
}

#[cfg(test)]
mod tests;
