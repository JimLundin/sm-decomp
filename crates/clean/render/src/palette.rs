use serde::{Deserialize, Serialize};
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
const SPRITE_ROWS_FROM: usize = 8;
const BACKGROUND_SETS: usize = 8;
/// The colours of the background's eight sets of sixteen.
const BACKGROUND_COLOURS: usize = 128;
/// A sprite shows nothing where its colour is its set's first, so a sprite set's colours are
/// seen from its second.
const FIRST_SEEN: usize = 1;

/// The colours of a sprite set that a sprite can show: every one but the set's first.
pub const SEEN_COLOURS: usize = 15;

/// The colours a sprite owner's set shows, whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenColours(pub [Colour; SEEN_COLOURS]);

impl SeenColours {
    pub const BLACK: Self = Self([Colour::BLACK; SEEN_COLOURS]);
}

/// A tileset's colours: the background's eight sets, the room's tiles' own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileColours(pub [RowColours; BACKGROUND_SETS]);

impl TileColours {
    /// The colours of the eight sets, set after set.
    #[must_use]
    pub fn colours(&self) -> Vec<Colour> {
        self.0.iter().flat_map(|set| set.0).collect()
    }
}

bounded_quantity! {
    /// One of the eight sets of colours the sprites on the screen share.
    pub struct SpriteSet(Bounded<u8, 0, LAST_ROW_OF_A_KIND>) as u8;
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

/// An owner colours were laid over that render's content gives no set; nothing was laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoOwnerSet(pub ColourOwner);

/// Where an owner's colours show: from the first colour they show, for as many as they span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    first: usize,
    span: usize,
}

impl Shown {
    fn of_sprite_set(set: SpriteSet) -> Self {
        let row = SPRITE_ROWS_FROM.saturating_add(usize::from(set.get()));
        Self {
            first: row.saturating_mul(ROW_COLOURS).saturating_add(FIRST_SEEN),
            span: SEEN_COLOURS,
        }
    }

    const TILES: Self = Self {
        first: 0,
        span: BACKGROUND_COLOURS,
    };
}

impl OwnerSets {
    /// Whether render's content gives `owner` a set.
    pub fn holds(&self, owner: ColourOwner) -> Result<(), NoOwnerSet> {
        self.shown(owner).map(|_| ())
    }

    /// Where `owner`'s colours show: the tiles' over the background's eight sets whole, every
    /// other owner's over its sprite set's seen colours.
    fn shown(&self, owner: ColourOwner) -> Result<Shown, NoOwnerSet> {
        let set = match owner {
            ColourOwner::Tiles => return Ok(Shown::TILES),
            ColourOwner::Beam => Some(self.beam),
            ColourOwner::Suit => Some(self.suit),
            ColourOwner::Flashing => Some(self.flashing),
            ColourOwner::Common => Some(self.common),
            ColourOwner::Actor(ActorOwner(number)) => self.actors.get(usize::from(number)).copied(),
        };
        set.map(Shown::of_sprite_set).ok_or(NoOwnerSet(owner))
    }
}

impl Palette {
    /// Lays `owner`'s colours where its set shows them, from the first colour it shows and
    /// never past the last. Owners that share a set show the colours laid last. An owner with
    /// no set is refused and nothing is laid.
    pub fn lay(
        &mut self,
        sets: &OwnerSets,
        owner: ColourOwner,
        colours: &[Colour],
    ) -> Result<(), NoOwnerSet> {
        let Shown { first, span } = sets.shown(owner)?;
        let slots = self.0.iter_mut().skip(first).take(span);
        for (slot, colour) in slots.zip(colours) {
            *slot = *colour;
        }
        Ok(())
    }
}
