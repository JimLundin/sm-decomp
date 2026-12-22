use serde::{Deserialize, Serialize};
use types::{bounded::Bounded, bounded_quantity};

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
        self.lay_from(first, colours.get(..span).unwrap_or(colours));
    }

    pub fn lay_from(&mut self, first: usize, colours: &[Colour]) {
        let Some(room) = self.0.get_mut(first..) else {
            return;
        };
        if let Some(target) = room.get_mut(..colours.len()) {
            target.copy_from_slice(colours);
        } else if let Some(source) = colours.get(..room.len()) {
            room.copy_from_slice(source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Colour, ColourOwner, OwnerSets, PALETTE_SLOTS, Palette, SpriteSet};

    #[test]
    fn beam_fills_only_the_visible_colours_of_its_sprite_row() {
        let sets = OwnerSets {
            beam: SpriteSet::new(6).unwrap(),
            suit: SpriteSet::new(1).unwrap(),
            flashing: SpriteSet::new(2).unwrap(),
            common: SpriteSet::new(3).unwrap(),
            actors_by_number: Vec::new(),
        };
        let old = Colour::new(31).unwrap();
        let colours: [Colour; 15] =
            core::array::from_fn(|i| Colour::new(u16::try_from(i).unwrap()).unwrap());
        let mut palette = Palette([old; PALETTE_SLOTS]);
        let mut expected = palette.clone();
        expected.0[225..240].copy_from_slice(&colours);

        palette.lay(&sets, ColourOwner::Beam, &colours).unwrap();

        assert_eq!(palette, expected);
    }

    #[test]
    fn the_three_channels_fill_exactly_the_admitted_colours() {
        assert_eq!(Colour::new(0), Some(Colour::BLACK));
        for bits in 0..=32767 {
            let colour = Colour::new(bits).unwrap();
            assert_eq!(Colour::from_channels(colour.channels()).bits(), bits);
        }
        assert!(Colour::new(32768).is_none());
        assert_eq!(Colour::from_channels([u16::MAX; 3]).bits(), 32767);
    }
}
