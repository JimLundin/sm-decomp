use core::ops::Range;
use data::spritemap::{SpriteAttributes, SpritemapEntry};
use render::budget::Placing;
use render::budget::{Placement, SlotsUsed};
use render::sprite::{SpriteDrawRequest, SpriteFigure, SpriteLayer};
use render::sprite::{SpriteFrame, SpriteRequestOutcome};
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

fn written(outcome: &SpriteRequestOutcome) -> usize {
    match outcome {
        SpriteRequestOutcome::Admitted {
            written: render::budget::Pieces(count),
            ..
        } => usize::from(*count),
        SpriteRequestOutcome::MissingLayer | SpriteRequestOutcome::OutsideWindow => 0,
    }
}

pub(crate) fn cursor_at(frame: &SpriteFrame, index: usize) -> Result<SlotsUsed, super::Refusal> {
    let ordinal = frame
        .outcomes
        .iter()
        .take(index)
        .map(written)
        .sum::<usize>();
    let next = frame.writes.get(ordinal);
    let count = match next.map(|write| write.placement) {
        Some(Placement::Slot(slot)) => slot.get(),
        Some(Placement::Beyond(setting)) => frame.rules().slots.slots().strict_add(setting.get()),
        None => return Ok(frame.next()),
    };
    SlotsUsed::restore(frame.rules(), count).map_err(|_| super::Refusal::InvalidCursor)
}

pub(crate) fn span(
    frame: &SpriteFrame,
    requests: Range<usize>,
) -> Result<Range<usize>, super::Refusal> {
    let start = cursor_at(frame, requests.start)?;
    let end = cursor_at(frame, requests.end)?;
    Ok(usize::from(start.count())..usize::from(end.count()))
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
