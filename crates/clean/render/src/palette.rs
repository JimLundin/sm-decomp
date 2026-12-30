use serde::{Deserialize, Serialize};
use types::{bounded::Bounded, bounded_quantity};

use crate::rejected::RenderContentError;

bounded_quantity! {
    pub struct Colour(Bounded<u16, 0, LAST_COLOUR>) as u16;
}

const LAST_COLOUR: u16 = 0x7FFF;
const CHANNEL: u16 = 0x1F;
const GREEN_AT: u32 = 5;
const BLUE_AT: u32 = 10;

impl Colour {
    pub const BLACK: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn bits(self) -> u16 {
        self.get()
    }

    #[must_use]
    pub const fn channels(self) -> [u16; 3] {
        [
            self.bits() & CHANNEL,
            (self.bits() >> GREEN_AT) & CHANNEL,
            (self.bits() >> BLUE_AT) & CHANNEL,
        ]
    }

    #[must_use]
    pub const fn from_channels([red, green, blue]: [u16; 3]) -> Self {
        let bits =
            (red & CHANNEL) | ((green & CHANNEL) << GREEN_AT) | ((blue & CHANNEL) << BLUE_AT);
        Self(Bounded::clamped(bits))
    }
}

pub const PALETTE_SLOTS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Colour>", into = "Vec<Colour>")]
pub struct Palette(pub [Colour; PALETTE_SLOTS]);

impl TryFrom<Vec<Colour>> for Palette {
    type Error = RenderContentError;

    fn try_from(colours: Vec<Colour>) -> Result<Self, Self::Error> {
        colours
            .try_into()
            .map(Self)
            .map_err(|_| RenderContentError::PaletteLength)
    }
}

impl From<Palette> for Vec<Colour> {
    fn from(palette: Palette) -> Self {
        let Palette(colours) = palette;
        Self::from(colours)
    }
}

pub const ROW_COLOURS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowColours(pub [Colour; ROW_COLOURS]);

impl RowColours {
    pub const BLACK: Self = Self([Colour::BLACK; ROW_COLOURS]);

    #[must_use]
    pub const fn seen(self) -> SeenColours {
        let [_, visible @ ..] = self.0;
        SeenColours(visible)
    }

    const fn colours(self) -> [Colour; ROW_COLOURS] {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palettes {
    pub current: Palette,
    pub target: Palette,
}

impl Palettes {
    pub const BLACK: Self = Self {
        current: Palette::BLACK,
        target: Palette::BLACK,
    };

    pub const fn show(&mut self, current: Palette) {
        self.current = current;
    }
}

const MAX_SET_INDEX: u16 = 7;
const SPRITE_ROWS_FROM: usize = 8;
const BACKGROUND_SETS: usize = 8;
const BACKGROUND_COLOURS: usize = BACKGROUND_SETS * ROW_COLOURS;
const HIDDEN_COLOUR_COUNT: usize = 1;

pub const SEEN_COLOURS: usize = ROW_COLOURS - HIDDEN_COLOUR_COUNT;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenColours(pub [Colour; SEEN_COLOURS]);

impl SeenColours {
    pub const BLACK: Self = Self([Colour::BLACK; SEEN_COLOURS]);

    const fn colours(&self) -> &[Colour; SEEN_COLOURS] {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileColours(pub [RowColours; BACKGROUND_SETS]);

impl TileColours {
    #[must_use]
    pub fn set_after_set(&self) -> Vec<Colour> {
        self.0.iter().flat_map(|set| set.colours()).collect()
    }
}

bounded_quantity! {
    pub struct SpriteSet(Bounded<u8, 0, MAX_SET_INDEX>) as u8;
}

impl SpriteSet {
    pub const FIRST: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn of<const SET: u16>() -> Self {
        Self(Bounded::constant::<SET>())
    }

    pub(crate) const fn successor(self) -> Option<Self> {
        match self.0.successor() {
            Some(next) => Some(Self(next)),
            None => None,
        }
    }

    #[must_use]
    pub const fn joined(self, other: Self) -> Self {
        let Self(bits) = other;
        Self(self.0.joined(bits))
    }
}

bounded_quantity! {
    pub struct TileSet(Bounded<u8, 0, MAX_SET_INDEX>) as u8;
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
    pub actors_by_number: Vec<Option<ActorSet>>,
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
                .saturating_add(HIDDEN_COLOUR_COUNT),
            span: SEEN_COLOURS,
        }
    }

    fn of_set(set: ActorSet) -> Self {
        Self::of_row(match set {
            ActorSet::Sprite(sprite) => sprite_row(sprite),
            ActorSet::Tile(tile) => usize::from(tile.get()),
        })
    }

    const BACKGROUND_SETS_WHOLE: Self = Self {
        first: 0,
        span: BACKGROUND_COLOURS,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ColourBand {
    owner: ColourOwner,
    offset: usize,
    width: usize,
}

impl ColourBand {
    #[must_use]
    pub const fn visible(owner: ColourOwner) -> Self {
        Self {
            owner,
            offset: 0,
            width: match owner {
                ColourOwner::Tiles => BACKGROUND_COLOURS,
                ColourOwner::Beam
                | ColourOwner::Suit
                | ColourOwner::Flashing
                | ColourOwner::Common
                | ColourOwner::Actor(_) => SEEN_COLOURS,
            },
        }
    }

    #[must_use]
    pub fn within_set(owner: ActorOwner, first: usize, width: usize) -> Option<Self> {
        let offset = first.checked_sub(HIDDEN_COLOUR_COUNT)?;
        if width == 0 || offset.checked_add(width)? > SEEN_COLOURS {
            return None;
        }
        Some(Self {
            owner: ColourOwner::Actor(owner),
            offset,
            width,
        })
    }

    #[must_use]
    pub const fn owner(self) -> ColourOwner {
        self.owner
    }

    pub(crate) const fn width(self) -> usize {
        self.width
    }

    pub fn lay(
        self,
        sets: &OwnerSets,
        palette: &mut Palette,
        colours: &[Colour],
    ) -> Result<(), NoOwnerSet> {
        let shown = sets.shown(self.owner)?;
        palette.lay_where_shown(
            ShownColours {
                first: shown.first.strict_add(self.offset),
                span: self.width,
            },
            colours,
        );
        Ok(())
    }
}

impl OwnerSets {
    pub fn holds(&self, owner: ColourOwner) -> Result<(), NoOwnerSet> {
        let _ = self.shown(owner)?;
        Ok(())
    }

    pub fn tile(&self, owner: ActorOwner) -> Result<TileSet, NoOwnerSet> {
        let named = ColourOwner::Actor(owner);
        match self.assigned_set(named)? {
            ActorSet::Tile(set) => Ok(set),
            ActorSet::Sprite(_) => Err(NoOwnerSet(named)),
        }
    }

    pub fn sprite(&self, owner: ColourOwner) -> Result<SpriteSet, NoOwnerSet> {
        match self.assigned_set(owner)? {
            ActorSet::Sprite(set) => Ok(set),
            ActorSet::Tile(_) => Err(NoOwnerSet(owner)),
        }
    }

    fn shown(&self, owner: ColourOwner) -> Result<ShownColours, NoOwnerSet> {
        match owner {
            ColourOwner::Tiles => Ok(ShownColours::BACKGROUND_SETS_WHOLE),
            ColourOwner::Beam
            | ColourOwner::Suit
            | ColourOwner::Flashing
            | ColourOwner::Common
            | ColourOwner::Actor(_) => self.assigned_set(owner).map(ShownColours::of_set),
        }
    }

    fn assigned_set(&self, owner: ColourOwner) -> Result<ActorSet, NoOwnerSet> {
        match owner {
            ColourOwner::Tiles => Err(NoOwnerSet(owner)),
            ColourOwner::Beam => Ok(ActorSet::Sprite(self.beam)),
            ColourOwner::Suit => Ok(ActorSet::Sprite(self.suit)),
            ColourOwner::Flashing => Ok(ActorSet::Sprite(self.flashing)),
            ColourOwner::Common => Ok(ActorSet::Sprite(self.common)),
            ColourOwner::Actor(ActorOwner(number)) => self
                .actors_by_number
                .get(usize::from(number))
                .copied()
                .flatten()
                .ok_or(NoOwnerSet(owner)),
        }
    }
}

fn sprite_row(set: SpriteSet) -> usize {
    SPRITE_ROWS_FROM.saturating_add(usize::from(set.get()))
}

impl Palette {
    pub const BLACK: Self = Self([Colour::BLACK; PALETTE_SLOTS]);

    #[must_use]
    pub fn get(&self, slot: usize) -> Option<Colour> {
        self.0.get(slot).copied()
    }

    #[must_use]
    pub fn bits(&self) -> [u16; PALETTE_SLOTS] {
        self.0.map(Colour::bits)
    }

    pub fn replace_sprite_row(&mut self, set: SpriteSet, colours: RowColours) {
        if let Some(row) = self
            .0
            .as_chunks_mut::<ROW_COLOURS>()
            .0
            .get_mut(sprite_row(set))
        {
            *row = colours.colours();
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

    pub fn lay_sprite_set(&mut self, set: SpriteSet, colours: &SeenColours) {
        self.lay_where_shown(
            ShownColours::of_set(ActorSet::Sprite(set)),
            colours.colours(),
        );
    }

    fn lay_where_shown(&mut self, ShownColours { first, span }: ShownColours, colours: &[Colour]) {
        self.lay_from(first, colours.get(..span).unwrap_or(colours));
    }

    pub fn lay_from(&mut self, first: usize, colours: &[Colour]) {
        let room = self.0.get_mut(first..).unwrap_or_default();
        let length = room.len().min(colours.len());
        let spans = room.get_mut(..length).zip(colours.get(..length));
        if let Some((target, source)) = spans {
            target.copy_from_slice(source);
        }
    }
}

#[cfg(test)]
mod tests;
