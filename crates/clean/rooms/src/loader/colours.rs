use render::{Colour, Palette, ROW_COLOURS};
use types::bounded::Bounded;
use types::bounded_quantity;

const LAST_SPRITE_ROW: u16 = 7;
const LAST_PALETTE_ROW: u16 = 15;
const LAST_COLOUR_IN_ROW: u16 = 15;

bounded_quantity! {
    pub struct SpriteRow(Bounded<u8, 0, LAST_SPRITE_ROW>) as u8;
}

bounded_quantity! {
    pub struct ColourInRow(Bounded<u8, 0, LAST_COLOUR_IN_ROW>) as u8;
}

bounded_quantity! {
    struct PaletteRow(Bounded<u8, 0, LAST_PALETTE_ROW>) as u8;
}

const FLASHING_SPRITE_ROW: u16 = 0;
const SUIT_SPRITE_ROW: u16 = 4;
const COMMON_SPRITE_ROW: u16 = 5;
const BEAM_SPRITE_ROW: u16 = 6;

pub const FLASHING_ROW: SpriteRow = SpriteRow(Bounded::constant::<FLASHING_SPRITE_ROW>());
pub const SUIT_ROW: SpriteRow = SpriteRow(Bounded::constant::<SUIT_SPRITE_ROW>());
pub const COMMON_ROW: SpriteRow = SpriteRow(Bounded::constant::<COMMON_SPRITE_ROW>());
pub const BEAM_ROW: SpriteRow = SpriteRow(Bounded::constant::<BEAM_SPRITE_ROW>());

pub const BACKGROUND_ROWS: usize = 8;

pub const FIRST_COLOUR: ColourInRow = ColourInRow(Bounded::LOWEST);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowOf {
    Background(usize),
    Sprite(SpriteRow),
}

impl RowOf {
    fn palette_row(self) -> Option<PaletteRow> {
        let row = match self {
            Self::Background(row) => row,
            Self::Sprite(row) => BACKGROUND_ROWS.checked_add(usize::from(row.get()))?,
        };
        PaletteRow::new(u8::try_from(row).ok()?)
    }
}

pub fn lay(palette: &mut Palette, row: RowOf, from: ColourInRow, colours: &[Colour]) {
    let Some(row) = row.palette_row() else {
        return;
    };
    let row_start = usize::from(row.get()).saturating_mul(ROW_COLOURS);
    let first = row_start.saturating_add(usize::from(from.get()));
    let row_end = row_start.saturating_add(ROW_COLOURS);
    let Some(slots) = palette.0.get_mut(first..row_end) else {
        return;
    };
    for (slot, colour) in slots.iter_mut().zip(colours) {
        *slot = *colour;
    }
}
