use render::{Colour, Palette, ROW_COLOURS, RowColours, SpriteSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImagePalette(pub u8);

pub(crate) const BOSS_PALETTE: ImagePalette = ImagePalette(7);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlashContents {
    Fill(Colour),
    Normal(RowColours),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlashRow {
    pub sprite: ImagePalette,
    pub colours: FlashContents,
}

impl FlashRow {
    pub fn apply_to(self, palette: &mut Palette) {
        let ImagePalette(sprite) = self.sprite;
        if let Some(set) = SpriteSet::new(sprite) {
            palette.replace_sprite_row(set, self.row_colours());
        }
    }

    #[must_use]
    pub const fn row_colours(self) -> RowColours {
        match self.colours {
            FlashContents::Fill(colour) => RowColours([colour; ROW_COLOURS]),
            FlashContents::Normal(row) => row,
        }
    }
}
