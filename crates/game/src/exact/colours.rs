use crate::state::video::CgramWord;

#[must_use]
pub fn palette(palette: &render::Palette) -> [CgramWord; render::PALETTE_SLOTS] {
    palette.0.map(|colour| CgramWord(colour.bits()))
}
