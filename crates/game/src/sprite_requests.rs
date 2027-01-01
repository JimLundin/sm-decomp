use data::spritemap::{SpriteAttributes, SpritemapEntry};
use render::budget::Placing;
use render::sprite::{SpriteDrawRequest, SpriteFigure, SpriteLayer};
use types::Pair;
use types::bounded::subtract_words;

#[must_use]
pub fn on_screen(at: u16, camera: u16) -> i32 {
    i32::from(subtract_words(at, camera).cast_signed())
}

pub(crate) fn lone(
    layer: SpriteLayer,
    at: Pair<i16>,
    look: SpriteAttributes,
) -> Option<SpriteDrawRequest> {
    let piece = SpritemapEntry {
        attributes: look,
        ..Default::default()
    }
    .wrapping_piece()?;
    let figure = SpriteFigure::new(Vec::from([piece]), Vec::new())?;
    Some(SpriteDrawRequest::unclipped(
        layer,
        figure,
        at,
        Placing::Lone,
    ))
}
