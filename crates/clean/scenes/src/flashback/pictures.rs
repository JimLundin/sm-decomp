use serde::Deserialize;
use types::{Pair, Parts, Px};

use crate::flashback::brain::BRAIN_ORIGIN;
use crate::flashback::bursts;
use crate::flashback::content::{BurstSize, EncounterContent};
use crate::flashback::palette::{BOSS_PALETTE, ImagePalette};
use crate::flashback::state::{
    Brain, BurstPlace, ClipImage, DrawRank, EncounterState, FlashbackBurst, Ring, RingPath,
};

const BURST_PALETTE: ImagePalette = ImagePalette(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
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

struct RankedDrawing {
    rank: DrawRank,
    drawing: FightDrawing,
}

impl RankedDrawing {
    const fn rank(&self) -> DrawRank {
        self.rank
    }
}

impl Ring {
    fn drawing(self, path: RingPath, content: &EncounterContent) -> Option<RankedDrawing> {
        let drawing = FightDrawing {
            art: Art::Ring(path),
            at: Pair {
                x: self.position.x.pixel(),
                y: self.position.y.pixel(),
            },
            image: content.ring.showing(self.clip)?.image,
            palette: BOSS_PALETTE,
        };
        Some(RankedDrawing {
            rank: self.rank,
            drawing,
        })
    }
}

impl FlashbackBurst {
    fn drawing(self, place: BurstPlace, content: &EncounterContent) -> Option<RankedDrawing> {
        let size = bursts::size(place);
        let drawing = FightDrawing {
            art: Art::FlashbackBurst { place, size },
            at: self.at,
            image: content.burst(size).showing(self.clip).copied().flatten()?,
            palette: BURST_PALETTE,
        };
        Some(RankedDrawing {
            rank: self.rank,
            drawing,
        })
    }
}

impl Brain {
    fn drawing(self, content: &EncounterContent) -> Option<FightDrawing> {
        Some(FightDrawing {
            art: Art::MotherBrain,
            at: BRAIN_ORIGIN,
            image: content.brain.showing(self.breath).copied()?,
            palette: BOSS_PALETTE,
        })
    }
}

fn by_rank(mut ranked: Vec<RankedDrawing>) -> Vec<RankedDrawing> {
    ranked.sort_by_key(RankedDrawing::rank);
    ranked
}

#[must_use]
pub fn pictures(state: &EncounterState, content: &EncounterContent) -> Vec<FightDrawing> {
    let rings = state
        .rings
        .iter()
        .filter_map(|(path, slot)| slot.and_then(|ring| ring.drawing(path, content)));
    let bursts = state
        .bursts
        .iter()
        .filter_map(|(place, slot)| slot.and_then(|burst| burst.drawing(place, content)));
    let ranked = by_rank(rings.chain(bursts).collect());
    let brain = state.brain.and_then(|brain| brain.drawing(content));
    ranked
        .into_iter()
        .map(|row| row.drawing)
        .chain(brain)
        .collect()
}
