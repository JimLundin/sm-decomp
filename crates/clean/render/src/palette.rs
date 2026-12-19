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

impl RowColours {
    #[must_use]
    pub const fn seen(self) -> SeenColours {
        let [_, visible @ ..] = self.0;
        SeenColours(visible)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palettes {
    pub current: Palette,
    pub target: Palette,
}

const LAST_ROW_OF_A_KIND: u16 = 7;
const SPRITE_ROWS_FROM: usize = 8;
const BACKGROUND_SETS: usize = 8;
const BACKGROUND_COLOURS: usize = BACKGROUND_SETS * ROW_COLOURS;
const SET_FIRST_COLOUR_UNSEEN: usize = 1;

pub const SEEN_COLOURS: usize = ROW_COLOURS - SET_FIRST_COLOUR_UNSEEN;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenColours(pub [Colour; SEEN_COLOURS]);

impl SeenColours {
    pub const BLACK: Self = Self([Colour::BLACK; SEEN_COLOURS]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileColours(pub [RowColours; BACKGROUND_SETS]);

impl TileColours {
    #[must_use]
    pub fn set_after_set(&self) -> Vec<Colour> {
        self.0.iter().flat_map(|set| set.0).collect()
    }
}

bounded_quantity! {
    pub struct SpriteSet(Bounded<u8, 0, LAST_ROW_OF_A_KIND>) as u8;
}

bounded_quantity! {
    pub struct TileSet(Bounded<u8, 0, LAST_ROW_OF_A_KIND>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorSet {
    Sprite(SpriteSet),
    Tile(TileSet),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ActorOwner(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourOwner {
    Tiles,
    Beam,
    Suit,
    Flashing,
    Common,
    Actor(ActorOwner),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnerSets {
    pub beam: SpriteSet,
    pub suit: SpriteSet,
    pub flashing: SpriteSet,
    pub common: SpriteSet,
    pub actors_by_number: Vec<ActorSet>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoOwnerSet(pub ColourOwner);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShownColours {
    first: usize,
    span: usize,
}

impl ShownColours {
    const fn of_row(row: usize) -> Self {
        Self {
            first: row
                .saturating_mul(ROW_COLOURS)
                .saturating_add(SET_FIRST_COLOUR_UNSEEN),
            span: SEEN_COLOURS,
        }
    }

    fn of_set(set: ActorSet) -> Self {
        Self::of_row(match set {
            ActorSet::Sprite(set) => sprite_row(set),
            ActorSet::Tile(set) => usize::from(set.get()),
        })
    }

    const BACKGROUND_SETS_WHOLE: Self = Self {
        first: 0,
        span: BACKGROUND_COLOURS,
    };
}

impl OwnerSets {
    pub fn holds(&self, owner: ColourOwner) -> Result<(), NoOwnerSet> {
        self.shown(owner).map(|_| ())
    }

    fn shown(&self, owner: ColourOwner) -> Result<ShownColours, NoOwnerSet> {
        let set = match owner {
            ColourOwner::Tiles => return Ok(ShownColours::BACKGROUND_SETS_WHOLE),
            ColourOwner::Beam => ActorSet::Sprite(self.beam),
            ColourOwner::Suit => ActorSet::Sprite(self.suit),
            ColourOwner::Flashing => ActorSet::Sprite(self.flashing),
            ColourOwner::Common => ActorSet::Sprite(self.common),
            ColourOwner::Actor(ActorOwner(number)) => *self
                .actors_by_number
                .get(usize::from(number))
                .ok_or(NoOwnerSet(owner))?,
        };
        Ok(ShownColours::of_set(set))
    }
}

fn sprite_row(set: SpriteSet) -> usize {
    SPRITE_ROWS_FROM.saturating_add(usize::from(set.get()))
}

impl Palette {
    pub fn replace_sprite_row(&mut self, set: SpriteSet, colours: RowColours) {
        if let Some(row) = self
            .0
            .as_chunks_mut::<ROW_COLOURS>()
            .0
            .get_mut(sprite_row(set))
        {
            *row = colours.0;
        }
    }

    pub fn lay(
        &mut self,
        sets: &OwnerSets,
        owner: ColourOwner,
        colours: &[Colour],
    ) -> Result<(), NoOwnerSet> {
        self.lay_where_shown(sets.shown(owner)?, colours);
        Ok(())
    }

    pub fn lay_over_sprite_set(&mut self, set: SpriteSet, colours: &SeenColours) {
        self.lay_where_shown(ShownColours::of_set(ActorSet::Sprite(set)), &colours.0);
    }

    fn lay_where_shown(&mut self, ShownColours { first, span }: ShownColours, colours: &[Colour]) {
        let shown = self.0.iter_mut().skip(first).take(span);
        for (colour_now, &laid) in shown.zip(colours) {
            *colour_now = laid;
        }
    }
}
