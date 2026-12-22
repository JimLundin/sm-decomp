use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{Flip, bounded_quantity};

const LAST_PICTURE: u16 = 511;
const LAST_COLOUR_ROW: u16 = 7;
const LAST_PRIORITY: u16 = 3;
const ART_PICTURES: u16 = 512;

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
    pub const fn from_wrapped(value: u16) -> Self {
        Self(Bounded::from_wrapped(value))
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
    pub(super) const fn resolved(self, art_base: SpriteArtBase, colours: SpriteColours) -> Self {
        let moved = self.on_art_base(art_base);
        Self {
            colour_row: coloured(moved.colour_row, colours),
            ..moved
        }
    }

    const fn on_art_base(self, art_base: SpriteArtBase) -> Self {
        let reach = self.picture.get().strict_add(art_base.get());
        let moved = Self {
            picture: SpritePicture(Bounded::clamped(reach % ART_PICTURES)),
            ..self
        };
        if reach >= ART_PICTURES {
            moved.carried()
        } else {
            moved
        }
    }

    const fn carried(self) -> Self {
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

const fn next_flip(flip: Flip) -> Flip {
    match flip {
        Flip::None => Flip::Across,
        Flip::Across => Flip::Down,
        Flip::Down => Flip::Both,
        Flip::Both => Flip::None,
    }
}

const fn coloured(own: SpriteColourRow, colours: SpriteColours) -> SpriteColourRow {
    match colours {
        SpriteColours::Own => own,
        SpriteColours::Replaced(row) => row,
        SpriteColours::Joined(row) => SpriteColourRow(own.0.joined(row.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::SpriteColourRow;

    #[test]
    fn wrapping_colour_rows_keep_the_low_three_bits_of_every_word() {
        for value in u16::MIN..=u16::MAX {
            assert_eq!(
                u16::from(SpriteColourRow::from_wrapped(value).get()),
                value % 8
            );
        }
        assert_eq!(SpriteColourRow::new(8), None);
    }
}
