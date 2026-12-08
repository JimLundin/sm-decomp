use crate::ceres::actors::RidleyColours;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteBank {
    Backgrounds,
    Pieces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteColours {
    pub bank: PaletteBank,
    pub palette: u8,
    pub first: u8,
    pub last: u8,
}

const BABY: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Pieces,
    palette: 3,
    first: 1,
    last: 15,
}];
const EYE: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Pieces,
    palette: 7,
    first: 12,
    last: 14,
}];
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
const BACKGROUND_BODY: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Backgrounds,
    palette: 5,
    first: 1,
    last: 15,
}];
const BACKGROUND_WALLS: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Backgrounds,
    palette: 2,
    first: 1,
    last: 8,
}];
const SPRITE_WALLS: [PaletteColours; 1] = [PaletteColours {
    bank: PaletteBank::Pieces,
    palette: 7,
    first: 1,
    last: 8,
}];

impl RidleyColours {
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
