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

pub(crate) fn mapped_run(
    requests: Vec<SpriteDrawRequest>,
) -> Result<Vec<SpriteDrawRequest>, super::Refusal> {
    let _ = requests
        .iter()
        .try_fold(0_u16, |sum, request| {
            sum.checked_add(request.figure.count().0)
        })
        .ok_or(super::Refusal::Pieces)?;
    Ok(requests)
}
