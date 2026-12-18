use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{Flip, bounded_quantity};

const LAST_PICTURE: u16 = 511;
const LAST_COLOUR_ROW: u16 = 7;
const LAST_PRIORITY: u16 = 3;
const ART_PICTURES: u16 = 512;
const FLIPS_IN_TURN: [Flip; 4] = [Flip::None, Flip::Across, Flip::Down, Flip::Both];

bounded_quantity! {
    pub struct SpritePicture(Bounded<u16, 0, LAST_PICTURE>) as u16;
}

impl SpritePicture {
    pub const FIRST: Self = Self(Bounded::LOWEST);
}

bounded_quantity! {
    pub struct SpriteColourRow(Bounded<u8, 0, LAST_COLOUR_ROW>) as u8;
}

impl SpriteColourRow {
    pub const FIRST: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn of<const ROW: u16>() -> Self {
        Self(Bounded::constant::<ROW>())
    }

    #[must_use]
    pub const fn from_wrapped(value: u16) -> Option<Self> {
        let [low, _] = (value & LAST_COLOUR_ROW).to_le_bytes();
        Self::new(low)
    }
}

bounded_quantity! {
    pub struct SpritePriority(Bounded<u8, 0, LAST_PRIORITY>) as u8;
}

impl SpritePriority {
    pub const BEHIND_ALL: Self = Self(Bounded::LOWEST);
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
    Replaced(SpriteColourRow),
    Joined(SpriteColourRow),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteLook {
    pub size: SpriteSize,
    pub picture: SpritePicture,
    pub colour_row: SpriteColourRow,
    pub priority: SpritePriority,
    pub flip: Flip,
}

impl SpriteLook {
    pub(super) fn resolved(self, art_base: SpritePicture, colours: SpriteColours) -> Self {
        let moved = self.on_art_base(art_base);
        Self {
            colour_row: coloured(moved.colour_row, colours),
            ..moved
        }
    }

    fn on_art_base(self, art_base: SpritePicture) -> Self {
        let reach = self.picture.get().strict_add(art_base.get());
        let past_the_last = reach.checked_sub(ART_PICTURES).and_then(SpritePicture::new);
        match (SpritePicture::new(reach), past_the_last) {
            (Some(picture), _) => Self { picture, ..self },
            (None, Some(picture)) => Self { picture, ..self }.carried(),
            (None, None) => self,
        }
    }

    fn carried(self) -> Self {
        if let Some(colour_row) = SpriteColourRow::new(self.colour_row.get().strict_add(1)) {
            return Self { colour_row, ..self };
        }
        let look = Self {
            colour_row: SpriteColourRow::FIRST,
            ..self
        };
        if let Some(priority) = SpritePriority::new(look.priority.get().strict_add(1)) {
            return Self { priority, ..look };
        }
        Self {
            priority: SpritePriority::BEHIND_ALL,
            flip: next_flip(look.flip),
            ..look
        }
    }
}

fn next_flip(flip: Flip) -> Flip {
    FLIPS_IN_TURN
        .iter()
        .cycle()
        .skip_while(|turn| **turn != flip)
        .nth(1)
        .copied()
        .unwrap_or(flip)
}

fn coloured(own: SpriteColourRow, colours: SpriteColours) -> SpriteColourRow {
    match colours {
        SpriteColours::Own => own,
        SpriteColours::Replaced(row) => row,
        SpriteColours::Joined(row) => SpriteColourRow::new(own.get() | row.get()).unwrap_or(row),
    }
}
