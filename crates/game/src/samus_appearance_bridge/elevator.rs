//! Check queued standing strips against the loaded art.

use data::assets::samus::body::StandingArt;
use data::dma::RomWords;
use samus_appearance::ElevatorArt;

/// The imported standing pictures and the strips their DMA descriptors name.
pub type Art = StandingArt<ElevatorArt<RomWords>>;

use crate::state::video::StandingStrips;

pub(crate) fn accepts(art: &Art, strips: StandingStrips) -> bool {
    if strips.upper_first.is_none() || strips.lower_first.is_none() {
        return false;
    }
    [
        strips.upper_first,
        strips.upper_second,
        strips.lower_first,
        strips.lower_second,
    ]
    .into_iter()
    .flatten()
    .all(|strip| {
        (1..=128).contains(&strip.words)
            && art
                .uploads
                .get(&strip)
                .is_some_and(|bytes| bytes.len() == usize::from(strip.words).wrapping_mul(2))
    })
}
