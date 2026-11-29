//! Spec: `ColoursWhere`. Where each colour set his turns show goes: the palette of the pieces
//! or of the backgrounds that wear it, and which of its colours.

use crate::actors::RidleyColours;

/// Which of the screen's two banks of eight palettes a palette is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteBank {
    /// The palettes of the backgrounds, 0 to 7.
    Backgrounds,
    /// The palettes of the pieces, 0 to 7.
    Pieces,
}

/// The palette's colours a colour set fills, from its first to its last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteColours {
    /// The palette's bank.
    pub bank: PaletteBank,
    /// The palette's number in its bank, 0 to 7.
    pub palette: u8,
    /// The first colour filled.
    pub first: u8,
    /// The last colour filled.
    pub last: u8,
}

/// The baby's set: piece palette 3, colours 1 to 15 (`BabyCries`).
const BABY: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Pieces,
    palette: 3,
    first: 1,
    last: 15,
}];
/// The eye's set: piece palette 7, colours 12 to 14 (`EyeFadesIn`).
const EYE: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Pieces,
    palette: 7,
    first: 12,
    last: 14,
}];
/// The body's set: piece palettes 7 and 1, colours 1 to 11 in each (`BodyFadesIn`).
const BODY: [PaletteColours; 2] = [
    PaletteColours {
        bank: PaletteBank::Pieces,
        palette: 7,
        first: 1,
        last: 11,
    },
    PaletteColours {
        bank: PaletteBank::Pieces,
        palette: 1,
        first: 1,
        last: 11,
    },
];
/// The getaway's and the flyby's body colours: background palette 5, colours 1 to 15
/// (`GetawayBackdrop`'s `BackgroundBody`, `GetawayPicture`).
const BACKGROUND_BODY: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Backgrounds,
    palette: 5,
    first: 1,
    last: 15,
}];
/// The getaway's walls in the background: background palette 2, colours 1 to 8
/// (`GetawayBackdrop`'s `BackgroundWalls`).
const BACKGROUND_WALLS: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Backgrounds,
    palette: 2,
    first: 1,
    last: 8,
}];
/// The getaway's walls among the pieces: piece palette 7, colours 1 to 8 (`GetawayBackdrop`'s
/// `SpriteWalls`).
const SPRITE_WALLS: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Pieces,
    palette: 7,
    first: 1,
    last: 8,
}];

impl RidleyColours {
    /// Spec: `ColoursWhere`. The palettes this set goes to, in order, and the colours of each
    /// it fills. So the eye's and the body's fade change the doors' palette too, which he is
    /// drawn in, while the door of his room keeps its own.
    #[must_use]
    pub const fn colours_where(self) -> &'static [PaletteColours] {
        match self {
            Self::Baby => &BABY,
            Self::Eye => &EYE,
            Self::Body => &BODY,
            Self::GetawayBody | Self::FlybyBody => &BACKGROUND_BODY,
            Self::GetawayWalls => &BACKGROUND_WALLS,
            Self::GetawaySpriteWalls => &SPRITE_WALLS,
        }
    }
}
