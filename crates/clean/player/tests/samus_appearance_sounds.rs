#![cfg(test)]

use player::appearance::PlayerSoundOffers;
use sound::{CueId, EffectOffer};

#[test]
fn every_subset_of_player_sounds_is_emitted_in_order() {
    let offers = [
        CueId::Footstep,
        CueId::Beam,
        CueId::Land,
        CueId::ItemSwitchClick,
        CueId::SpinEnded,
    ]
    .map(EffectOffer::usual);

    for selection in 0..(1_usize << offers.len()) {
        let take = |index| {
            offers
                .get(index)
                .copied()
                .filter(|_| is_selected(selection, index))
        };
        let sounds = PlayerSoundOffers {
            stride: take(0),
            clip: take(1),
            selected_figure: take(2),
            palette: take(3),
            drawing: take(4),
        };
        let expected: Vec<EffectOffer> = offers
            .into_iter()
            .enumerate()
            .filter(|&(index, _)| is_selected(selection, index))
            .map(|(_, offer)| offer)
            .collect();
        assert_eq!(
            sounds.offers().collect::<Vec<_>>(),
            expected,
            "{selection:05b}"
        );
    }
}

const fn is_selected(selection: usize, index: usize) -> bool {
    selection & (1_usize << index) != 0
}
