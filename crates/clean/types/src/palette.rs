use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Colour(u16);

impl TryFrom<u16> for Colour {
    type Error = &'static str;

    fn try_from(bits: u16) -> Result<Self, Self::Error> {
        Self::new(bits).ok_or("colour must have three five-bit channels")
    }
}

impl From<Colour> for u16 {
    fn from(colour: Colour) -> Self {
        colour.bits()
    }
}

const LAST_COLOUR: u16 = 0x7FFF;
const CHANNEL: u16 = 0x1F;
const GREEN_AT: u32 = 5;
const BLUE_AT: u32 = 10;

impl Colour {
    pub const BLACK: Self = Self(0);

    #[must_use]
    pub const fn new(bits: u16) -> Option<Self> {
        if bits <= LAST_COLOUR {
            Some(Self(bits))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn bits(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn channels(self) -> [u16; 3] {
        [
            self.0 & CHANNEL,
            (self.0 >> GREEN_AT) & CHANNEL,
            (self.0 >> BLUE_AT) & CHANNEL,
        ]
    }

    #[must_use]
    pub const fn from_channels([red, green, blue]: [u16; 3]) -> Self {
        Self((red & CHANNEL) | ((green & CHANNEL) << GREEN_AT) | ((blue & CHANNEL) << BLUE_AT))
    }
}

pub const PALETTE_SLOTS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Colour>", into = "Vec<Colour>")]
pub struct Palette(pub [Colour; PALETTE_SLOTS]);

impl TryFrom<Vec<Colour>> for Palette {
    type Error = &'static str;

    fn try_from(colours: Vec<Colour>) -> Result<Self, Self::Error> {
        colours
            .try_into()
            .map(Self)
            .map_err(|_| "palette must have 256 colours")
    }
}

impl From<Palette> for Vec<Colour> {
    fn from(palette: Palette) -> Self {
        Self::from(palette.0)
    }
}

pub const ROW_COLOURS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowColours(pub [Colour; ROW_COLOURS]);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palettes {
    pub current: Palette,
    pub target: Palette,
}
