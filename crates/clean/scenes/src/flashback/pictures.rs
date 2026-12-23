use types::{Pair, Parts, Px};

use crate::flashback::brain::BRAIN_ORIGIN;
use crate::flashback::bursts;
use crate::flashback::content::{BurstSize, EncounterContent};
use crate::flashback::palette::{BOSS_PALETTE, ImagePalette};
use crate::flashback::state::{BurstPlace, ClipImage, DrawRank, EncounterState, RingPath};

const BURST_PALETTE: ImagePalette = ImagePalette(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    MotherBrain,
    Ring(RingPath),
    FlashbackBurst { place: BurstPlace, size: BurstSize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightDrawing {
    pub art: Art,
    pub at: Pair<Px>,
    pub image: ClipImage,
    pub palette: ImagePalette,
}

#[must_use]
pub fn pictures(state: &EncounterState, content: &EncounterContent) -> Vec<FightDrawing> {
    let rings = state.rings.iter().filter_map(|(path, ring)| {
        let current = (*ring)?;
        let drawing = FightDrawing {
            art: Art::Ring(path),
            at: Pair {
                x: current.position.x.pixel(),
                y: current.position.y.pixel(),
            },
            image: content.ring.showing(current.clip)?.image,
            palette: BOSS_PALETTE,
        };
        Some((current.rank, drawing))
    });
    let bursts = state.bursts.iter().filter_map(|(place, burst)| {
        let current = (*burst)?;
        let size = bursts::size(place);
        let drawing = FightDrawing {
            art: Art::FlashbackBurst { place, size },
            at: current.at,
            image: (content.burst(size).showing(current.clip).copied()?)?,
            palette: BURST_PALETTE,
        };
        Some((current.rank, drawing))
    });
    let mut ranked: Vec<(DrawRank, FightDrawing)> = rings.chain(bursts).collect();
    ranked.sort_by_key(|&(rank, _)| rank);
    let brain = state.brain.and_then(|brain| {
        Some(FightDrawing {
            art: Art::MotherBrain,
            at: BRAIN_ORIGIN,
            image: content.brain.showing(brain.breath).copied()?,
            palette: BOSS_PALETTE,
        })
    });
    ranked
        .into_iter()
        .map(|(_, drawing)| drawing)
        .chain(brain)
        .collect()
}
