use types::{Look, bounded::Bounded, bounded_quantity};

use crate::grid::Grid;

bounded_quantity! {
    pub struct ColourSet(Bounded<u8, 0, 7>) as u8;
}

impl ColourSet {
    pub(crate) const UNPUBLISHED: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn number(self) -> u8 {
        self.get()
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

const SET_TWO: u16 = 2;
const SET_THREE: u16 = 3;
const SET_FOUR: u16 = 4;
const SET_FIVE: u16 = 5;
const SET_SEVEN: u16 = 7;

pub(crate) const BLANK_COLOURS: ColourSet = ColourSet(Bounded::constant::<SET_THREE>());
pub(crate) const DIGIT_COLOURS: ColourSet = ColourSet(Bounded::constant::<SET_THREE>());
pub(crate) const FULL_TANK_COLOURS: ColourSet = ColourSet(Bounded::constant::<SET_TWO>());
pub(crate) const EMPTY_TANK_COLOURS: ColourSet = ColourSet(Bounded::constant::<SET_FIVE>());
pub(crate) const SIGN_LIT: ColourSet = ColourSet(Bounded::constant::<SET_SEVEN>());
pub(crate) const SIGN_DIM: ColourSet = ColourSet(Bounded::constant::<SET_THREE>());
pub(crate) const PLAIN: ColourSet = ColourSet(Bounded::constant::<SET_FIVE>());
pub(crate) const HIGHLIGHTED: ColourSet = ColourSet(Bounded::constant::<SET_FOUR>());
pub(crate) const EXPLORED: ColourSet = ColourSet(Bounded::constant::<SET_TWO>());
pub(crate) const CHARTED: ColourSet = ColourSet(Bounded::constant::<SET_THREE>());
pub(crate) const BLINK: ColourSet = ColourSet(Bounded::constant::<SET_SEVEN>());
