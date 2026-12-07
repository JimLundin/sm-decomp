use render::{Colour, ROW_COLOURS, RowColours};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImagePalette(pub u8);

pub const BOSS_PALETTE: ImagePalette = ImagePalette(7);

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
    #[must_use]
    pub const fn row_colours(self) -> RowColours {
        match self.colours {
            FlashContents::Fill(colour) => RowColours([colour; ROW_COLOURS]),
            FlashContents::Normal(row) => row,
        }
    }
}
