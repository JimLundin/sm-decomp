//! Spec: CountdownLayout. How a shown countdown is laid out as figures: the word TIME at its
//! place and its six digits in a row beside it, at fixed distances, all in one colour set, as
//! one capped draw for the budget of sprites.
//!
//! The figures themselves are content: the importer supplies each figure's pieces, where they
//! sit around the figure's own place, and how many there are. Where each figure sits around the
//! countdown's place, and its colours, are laid out here; the sprite encoder places each
//! figure's pieces at the figure's place.

use enum_map::{Enum, EnumMap};
use types::Pair;
use types::sprite_budget::{Draw, Pieces};

use crate::countdown::{CountdownPicture, PicturePlace, TimeLeft};

/// The digits are decimal: a pair's tens and units.
const DECIMAL: u32 = 10;
/// The decimal digits, 0 to 9.
const DIGITS: usize = 10;

/// A decimal digit, 0 to 9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digit(u8);

impl Digit {
    /// The digit `value`, if it is one: at most 9.
    #[must_use]
    pub fn new(value: u8) -> Option<Self> {
        (usize::from(value) < DIGITS).then_some(Self(value))
    }

    /// Its value.
    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }

    /// The units digit of `number`: `number mod 10`.
    fn units(number: u32) -> Self {
        Self(u8::try_from(number % DECIMAL).unwrap_or_default())
    }
}

/// The digits key the figures' piece counts, a table with one count for each.
impl Enum for Digit {
    type Array<V> = [V; DIGITS];

    fn from_usize(value: usize) -> Self {
        Self(u8::try_from(value % DIGITS).unwrap_or_default())
    }

    fn into_usize(self) -> usize {
        usize::from(self.0)
    }
}

/// One of the countdown's figures: the word TIME, or a digit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    /// The word TIME.
    Time,
    /// A digit, 0 to 9.
    Digit(Digit),
}

/// How many pieces each figure has: content the importer supplies, with the pieces themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigurePieces {
    /// The word TIME's.
    pub time: Pieces,
    /// Each digit's.
    pub digits: EnumMap<Digit, Pieces>,
}

impl FigurePieces {
    /// The pieces `figure` has.
    #[must_use]
    pub fn of(&self, figure: Figure) -> Pieces {
        match figure {
            Figure::Time => self.time,
            Figure::Digit(digit) => self.digits[digit],
        }
    }
}

/// A figure at its place, in whole screen pixels: the sprite encoder places the figure's
/// pieces around it, as the importer gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedFigure {
    /// The figure.
    pub figure: Figure,
    /// Its place in whole screen pixels.
    pub at: Pair<u16>,
}

/// A colour set of the sprites' eight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteColourSet(u8);

impl SpriteColourSet {
    /// Its number.
    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }
}

/// Spec: CountdownLayout. The sprites' colour set every piece of every figure is in, whatever
/// colour set the importer gives the piece: 5.
pub const COUNTDOWN_COLOURS: SpriteColourSet = SpriteColourSet(5);

/// A part of the time left the digits show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimePart {
    /// Its whole minutes.
    Minutes,
    /// Its seconds past them.
    Seconds,
    /// Its hundredths past those.
    Hundredths,
}

impl TimePart {
    /// The part's value in `time`.
    const fn of(self, time: TimeLeft) -> u32 {
        let [minutes, seconds, hundredths] = time.shown();
        match self {
            Self::Minutes => minutes,
            Self::Seconds => seconds,
            Self::Hundredths => hundredths,
        }
    }
}

/// What a figure of the row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    /// The word TIME.
    Word,
    /// A part's tens digit, 0 included.
    Tens(TimePart),
    /// A part's units digit.
    Units(TimePart),
}

impl Shows {
    /// The figure it shows for `time`.
    fn figure(self, time: TimeLeft) -> Figure {
        match self {
            Self::Word => Figure::Time,
            Self::Tens(part) => Figure::Digit(Digit::units(part.of(time) / DECIMAL)),
            Self::Units(part) => Figure::Digit(Digit::units(part.of(time))),
        }
    }
}

/// The figures a shown countdown has.
const FIGURES: usize = 7;

/// Spec: CountdownLayout. The seven figures in the order the sprite encoder draws them, each
/// with its distance across from the countdown's place, in whole pixels: the word TIME at it;
/// the minutes' tens and units 28 and 20 left of it; the seconds' 4 left and 4 right; the
/// hundredths' 20 and 28 right. So the minutes' and hundredths' pairs sit 24 pixels either side
/// of the seconds', each digit 8 after the one before it within its pair. Every figure sits on
/// the countdown's row.
const ROW: [(Shows, i16); FIGURES] = [
    (Shows::Word, 0),
    (Shows::Tens(TimePart::Minutes), -28),
    (Shows::Units(TimePart::Minutes), -20),
    (Shows::Tens(TimePart::Seconds), -4),
    (Shows::Units(TimePart::Seconds), 4),
    (Shows::Tens(TimePart::Hundredths), 20),
    (Shows::Units(TimePart::Hundredths), 28),
];

/// Spec: CountdownLayout. A shown countdown, laid out: its seven figures at their places, their
/// colour set, and the one draw they make for the budget of sprites.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountdownFigures {
    /// The figures, in the order the sprite encoder draws them: where two overlap, the earlier
    /// is in front of the later.
    pub figures: [PlacedFigure; FIGURES],
    /// The sprites' colour set every piece of every figure is in.
    pub colours: SpriteColourSet,
    /// The one draw, `Capped`, of every piece of the seven figures, the figures in order and
    /// each figure's pieces in the importer's order; its count is the sum of their pieces. The
    /// sprite table fills, if it does, in that order: the pieces it has no slot for are the
    /// last ones, from the hundredths' units back.
    pub draw: Draw,
}

impl CountdownPicture {
    /// Spec: CountdownLayout. The picture laid out as figures: a shown countdown's seven figures
    /// at their places, in the sprites' colour set 5, as one capped draw of all their pieces. A
    /// picture absent has no figures and no draw; one kept has none either, as the figures shown
    /// last stay up. A shown place is always on the screen (`PicturePlace`), so every piece is.
    #[must_use]
    pub fn layout(self, pieces: &FigurePieces) -> Option<CountdownFigures> {
        match self {
            Self::Absent | Self::Kept => None,
            Self::Shown { place, time } => Some(laid_out(place, time, pieces)),
        }
    }
}

/// Spec: CountdownLayout. The figures of `time` shown at `place`, and their draw.
fn laid_out(place: PicturePlace, time: TimeLeft, pieces: &FigurePieces) -> CountdownFigures {
    let Pair { x, y } = place.pixels();
    let figures = ROW.map(|(shows, across)| PlacedFigure {
        figure: shows.figure(time),
        at: Pair {
            x: x.saturating_add_signed(across),
            y,
        },
    });
    let count = figures
        .iter()
        .map(|placed| pieces.of(placed.figure).0)
        .fold(0, u16::saturating_add);
    CountdownFigures {
        figures,
        colours: COUNTDOWN_COLOURS,
        draw: Draw::Capped(Pieces(count)),
    }
}
