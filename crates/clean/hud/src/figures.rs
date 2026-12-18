use enum_map::{Enum, EnumMap};
use render::budget::{Draw, Pieces};
use render::sprite::SpriteColourRow;
use types::Pair;

use crate::countdown::{CountdownPicture, PicturePlace, TimeLeft};

const DECIMAL: u32 = 10;
const DIGITS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digit(u8);

impl Digit {
    #[must_use]
    pub fn new(value: u8) -> Option<Self> {
        if usize::from(value) < DIGITS {
            Some(Self(value))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }

    fn units(number: u32) -> Self {
        Self(u8::try_from(number % DECIMAL).unwrap_or_default())
    }
}

impl Enum for Digit {
    type Array<V> = [V; DIGITS];

    fn from_usize(value: usize) -> Self {
        Self(u8::try_from(value % DIGITS).unwrap_or_default())
    }

    fn into_usize(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

const COUNTDOWN_ROW: u8 = 5;

pub const COUNTDOWN_COLOURS: SpriteColourSet = match SpriteColourRow::new(COUNTDOWN_ROW) {
    Some(row) => SpriteColourSet(row),
    None => SpriteColourSet(SpriteColourRow::FIRST),
};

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

const ROW: [(Shows, i16); FIGURES] = [
    (Shows::Word, 0),
    (Shows::Tens(TimePart::Minutes), -28),
    (Shows::Units(TimePart::Minutes), -20),
    (Shows::Tens(TimePart::Seconds), -4),
    (Shows::Units(TimePart::Seconds), 4),
    (Shows::Tens(TimePart::Hundredths), 20),
    (Shows::Units(TimePart::Hundredths), 28),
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
    let count = total_pieces(&figures, pieces).unwrap_or(Pieces(u16::MAX));
    CountdownFigures {
        figures,
        colours: COUNTDOWN_COLOURS,
        draw: Draw::Capped(count),
    }
}

pub fn placed_figures(place: PicturePlace, time: TimeLeft) -> [PlacedFigure; FIGURES] {
    let Pair { x, y } = place.pixels();
    ROW.map(|(shows, across)| PlacedFigure {
        figure: shows.figure(time),
        at: Pair {
            x: x.saturating_add_signed(across),
            y,
        },
    })
}

pub fn total_pieces(figures: &[PlacedFigure; FIGURES], pieces: &FigurePieces) -> Option<Pieces> {
    figures
        .iter()
        .try_fold(0, |total: u16, placed| {
            total.checked_add(pieces.of(placed.figure).0)
        })
        .map(Pieces)
}
