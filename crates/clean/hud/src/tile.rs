use types::Look;

use crate::grid::Grid;

const COLOUR_SETS: u8 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct ColourSet(u8);

impl TryFrom<u8> for ColourSet {
    type Error = &'static str;

    fn try_from(number: u8) -> Result<Self, Self::Error> {
        Self::new(number).ok_or("colour set must be 0 to 7")
    }
}

impl From<ColourSet> for u8 {
    fn from(colours: ColourSet) -> Self {
        colours.number()
    }
}

impl ColourSet {
    pub(crate) const UNPUBLISHED: Self = Self(0);

    #[must_use]
    pub const fn new(number: u8) -> Option<Self> {
        if number < COLOUR_SETS {
            Some(Self(number))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Tile {
    pub look: Look,
    pub colours: ColourSet,
}

impl Tile {
    #[must_use]
    pub const fn new(look: Look, colours: ColourSet) -> Self {
        Self { look, colours }
    }

    #[must_use]
    pub const fn in_colours(self, colours: ColourSet) -> Self {
        Self::new(self.look, colours)
    }
}

pub type HudGrid = Grid<Tile, 32, 3>;

pub const BLANK_COLOURS: ColourSet = ColourSet(3);
pub const DIGIT_COLOURS: ColourSet = ColourSet(3);
pub const FULL_TANK_COLOURS: ColourSet = ColourSet(2);
pub const EMPTY_TANK_COLOURS: ColourSet = ColourSet(5);
pub const SIGN_LIT: ColourSet = ColourSet(7);
pub const SIGN_DIM: ColourSet = ColourSet(3);
pub const PLAIN: ColourSet = ColourSet(5);
pub const HIGHLIGHTED: ColourSet = ColourSet(4);
pub const EXPLORED: ColourSet = ColourSet(2);
pub const CHARTED: ColourSet = ColourSet(3);
pub const BLINK: ColourSet = ColourSet(7);
