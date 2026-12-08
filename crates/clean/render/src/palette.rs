use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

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

const LAST_ROW_OF_A_KIND: u16 = 7;
const LAST_COLOUR_IN_ROW: u16 = 15;
const SPRITE_ROWS_FROM: usize = 8;
const BACKGROUND_SETS: usize = 8;

bounded_quantity! {
    pub struct BackgroundRow(Bounded<u8, 0, LAST_ROW_OF_A_KIND>) as u8;
}

bounded_quantity! {
    /// One of the eight sets of colours the sprites on the screen share.
    pub struct SpriteSet(Bounded<u8, 0, LAST_ROW_OF_A_KIND>) as u8;
}

bounded_quantity! {
    pub struct ColourInRow(Bounded<u8, 0, LAST_COLOUR_IN_ROW>) as u8;
}

impl BackgroundRow {
    pub const FIRST: Self = Self(Bounded::LOWEST);
}

impl ColourInRow {
    pub const FIRST: Self = Self(Bounded::LOWEST);
    /// A sprite shows nothing where its colour is its set's first, so colours that name no
    /// first colour start at the second.
    pub const FIRST_SEEN: Self = Self::of::<1>();

    #[must_use]
    pub const fn of<const COLOUR: u16>() -> Self {
        Self(Bounded::constant::<COLOUR>())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaletteRow {
    Background(BackgroundRow),
    Sprite(SpriteSet),
}

impl PaletteRow {
    fn number(self) -> usize {
        match self {
            Self::Background(row) => usize::from(row.get()),
            Self::Sprite(set) => SPRITE_ROWS_FROM.saturating_add(usize::from(set.get())),
        }
    }
}

/// An owner the content names for a species' colours or a family's own, numbered from 0; the
/// number says nothing of the set it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ActorOwner(pub u16);

/// What a set of colours belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourOwner {
    Tiles,
    Beam,
    Suit,
    Flashing,
    Common,
    Actor(ActorOwner),
}

/// Which set each owner takes, as the content gives it. The room's tiles take the background's
/// eight sets; every other owner takes one sprite set, and owners may share one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnerSets {
    pub beam: SpriteSet,
    pub suit: SpriteSet,
    pub flashing: SpriteSet,
    pub common: SpriteSet,
    /// The set of each actor owner, by its number.
    pub actors: Vec<SpriteSet>,
}

impl OwnerSets {
    /// The first set `owner` takes and how many sets it spans, or none for an actor owner the
    /// content gives no set.
    #[must_use]
    pub fn sets_of(&self, owner: ColourOwner) -> Option<(PaletteRow, usize)> {
        let sprite = |set: SpriteSet| (PaletteRow::Sprite(set), 1);
        match owner {
            ColourOwner::Tiles => Some((
                PaletteRow::Background(BackgroundRow::FIRST),
                BACKGROUND_SETS,
            )),
            ColourOwner::Beam => Some(sprite(self.beam)),
            ColourOwner::Suit => Some(sprite(self.suit)),
            ColourOwner::Flashing => Some(sprite(self.flashing)),
            ColourOwner::Common => Some(sprite(self.common)),
            ColourOwner::Actor(ActorOwner(number)) => {
                self.actors.get(usize::from(number)).copied().map(sprite)
            }
        }
    }
}

impl Palette {
    pub fn lay(&mut self, row: PaletteRow, from: ColourInRow, colours: &[Colour]) {
        let first = row
            .number()
            .saturating_mul(ROW_COLOURS)
            .saturating_add(usize::from(from.get()));
        for (slot, colour) in self.0.iter_mut().skip(first).zip(colours) {
            *slot = *colour;
        }
    }

    /// Lays colours over the sets `owner` takes, from `from`, never past them. Owners that share
    /// a set show the colours laid last.
    pub fn lay_owned(
        &mut self,
        sets: &OwnerSets,
        owner: ColourOwner,
        from: ColourInRow,
        colours: &[Colour],
    ) {
        let Some((row, spanned)) = sets.sets_of(owner) else {
            return;
        };
        let room = spanned
            .saturating_mul(ROW_COLOURS)
            .saturating_sub(usize::from(from.get()));
        self.lay(row, from, colours.get(..room).unwrap_or(colours));
    }

    /// The colours the sets `owner` takes now show: by the sharing rule, the colours laid last
    /// over each.
    #[must_use]
    pub fn of_owner(&self, sets: &OwnerSets, owner: ColourOwner) -> &[Colour] {
        let Some((row, spanned)) = sets.sets_of(owner) else {
            return &[];
        };
        let first = row.number().saturating_mul(ROW_COLOURS);
        let end = first.saturating_add(spanned.saturating_mul(ROW_COLOURS));
        self.0.get(first..end).unwrap_or_default()
    }
}
