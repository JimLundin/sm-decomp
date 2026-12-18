use crate::state::video::CgramWord;

pub(crate) fn palette(palette: &render::Palette) -> [CgramWord; render::PALETTE_SLOTS] {
    palette.0.map(|colour| CgramWord(colour.bits()))
}
