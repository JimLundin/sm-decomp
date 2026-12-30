use serde::{Deserialize, Serialize};
use types::bounded::{Bounded, Carry};
use types::{Flip, bounded_quantity};

use crate::palette::{ColourOwner, NoOwnerSet, OwnerSets, SpriteSet};

const LAST_PICTURE: u16 = 511;
const PICTURE_COUNT: u16 = LAST_PICTURE.strict_add(1);
const LAST_PRIORITY: u16 = 3;

bounded_quantity! {
    pub struct SpritePicture(Bounded<u16, 0, LAST_PICTURE>) as u16;
}

bounded_quantity! {
    pub struct SpriteArtBase(Bounded<u16, 0, LAST_PICTURE>) as u16;
}

impl SpriteArtBase {
    pub const ZERO: Self = Self(Bounded::LOWEST);
}

impl SpritePicture {
    pub const FIRST: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn from_wrapped(value: u16) -> Self {
        Self(Bounded::clamped(value % PICTURE_COUNT))
    }
}

bounded_quantity! {
    pub struct SpritePriority(Bounded<u8, 0, LAST_PRIORITY>) as u8;
}

impl SpritePriority {
    pub const BEHIND_ALL: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn from_wrapped(value: u16) -> Self {
        Self(Bounded::from_wrapped(value))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpriteSize {
    Small,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteColours {
    Own,
    Owner(ColourOwner),
    JoinedOwner(ColourOwner),
}

impl SpriteColours {
    pub(super) fn resolve(self, sets: &OwnerSets) -> Result<ResolvedColours, NoOwnerSet> {
        match self {
            Self::Own => Ok(ResolvedColours::Own),
            Self::Owner(owner) => sets.sprite(owner).map(ResolvedColours::Replaced),
            Self::JoinedOwner(owner) => sets.sprite(owner).map(ResolvedColours::Joined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum ResolvedColours {
    Own,
    Replaced(SpriteSet),
    Joined(SpriteSet),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteLook {
    pub size: SpriteSize,
    pub picture: SpritePicture,
    pub colour_row: SpriteSet,
    pub priority: SpritePriority,
    pub flip: Flip,
}

impl SpriteLook {
    pub(super) const fn resolved(self, art_base: SpriteArtBase, colours: ResolvedColours) -> Self {
        let moved = self.on_art_base(art_base);
        Self {
            colour_row: coloured(moved.colour_row, colours),
            ..moved
        }
    }

    const fn on_art_base(self, art_base: SpriteArtBase) -> Self {
        let SpritePicture(picture) = self.picture;
        let SpriteArtBase(base) = art_base;
        let sum = picture.add_with_overflow(base);
        let moved = Self {
            picture: SpritePicture(sum.value),
            ..self
        };
        match sum.carry {
            Carry::Clear => moved,
            Carry::Set => moved.carried(),
        }
    }

    const fn carried(self) -> Self {
        let SpritePriority(layer) = self.priority;
        match self.colour_row.successor() {
            Some(colour) => Self {
                colour_row: colour,
                ..self
            },
            None => match layer.successor() {
                Some(priority) => Self {
                    colour_row: SpriteSet::FIRST,
                    priority: SpritePriority(priority),
                    ..self
                },
                None => Self {
                    colour_row: SpriteSet::FIRST,
                    priority: SpritePriority::BEHIND_ALL,
                    flip: next_flip(self.flip),
                    ..self
                },
            },
        }
    }
}

const fn next_flip(flip: Flip) -> Flip {
    match flip {
        Flip::None => Flip::Across,
        Flip::Across => Flip::Down,
        Flip::Down => Flip::Both,
        Flip::Both => Flip::None,
    }
}

const fn coloured(own: SpriteSet, colours: ResolvedColours) -> SpriteSet {
    match colours {
        ResolvedColours::Own => own,
        ResolvedColours::Replaced(set) => set,
        ResolvedColours::Joined(set) => own.joined(set),
    }
}
