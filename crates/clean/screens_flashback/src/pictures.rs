use core::num::Wrapping;

use types::flashback::{
    BreathStep, BurstPlace, BurstStep, DrawRank, EncounterState, RingPath, RingStep,
};
use types::{Pair, Parts, Px};

pub const BRAIN_ORIGIN: Pair<Px> = Pair {
    x: Wrapping(56),
    y: Wrapping(111),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImagePalette(pub u8);

pub const BOSS_PALETTE: ImagePalette = ImagePalette(7);
const BURST_PALETTE: ImagePalette = ImagePalette(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipImage(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    MotherBrain,
    Ring(RingPath),
    Burst(BurstPlace),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawing {
    pub art: Art,
    pub at: Pair<Px>,
    pub image: ClipImage,
    pub palette: ImagePalette,
}

const fn breath_image(step: BreathStep) -> ClipImage {
    match step {
        BreathStep::First => ClipImage(1),
        BreathStep::Second | BreathStep::Fourth => ClipImage(2),
        BreathStep::Third => ClipImage(3),
    }
}

const fn ring_image(step: RingStep) -> ClipImage {
    match step {
        RingStep::FormingFirst | RingStep::MovingSecond => ClipImage(1),
        RingStep::FormingSecond | RingStep::MovingFirst | RingStep::MovingThird => ClipImage(2),
        RingStep::FormingThird | RingStep::MovingFourth => ClipImage(3),
    }
}

const fn burst_image(step: BurstStep) -> Option<ClipImage> {
    match step {
        BurstStep::Waiting | BurstStep::Blank => None,
        BurstStep::First => Some(ClipImage(1)),
        BurstStep::Second => Some(ClipImage(2)),
        BurstStep::Third => Some(ClipImage(3)),
        BurstStep::Fourth => Some(ClipImage(4)),
        BurstStep::Fifth => Some(ClipImage(5)),
        BurstStep::Sixth => Some(ClipImage(6)),
    }
}

#[must_use]
pub fn pictures(state: &EncounterState) -> Vec<Drawing> {
    let rings = state.rings.iter().filter_map(|(path, ring)| {
        ring.map(|ring| {
            let drawing = Drawing {
                art: Art::Ring(path),
                at: Pair {
                    x: ring.position.x.pixel(),
                    y: ring.position.y.pixel(),
                },
                image: ring_image(ring.clip.step),
                palette: BOSS_PALETTE,
            };
            (ring.rank, drawing)
        })
    });
    let bursts = state.bursts.iter().filter_map(|(place, burst)| {
        let burst = (*burst)?;
        let drawing = Drawing {
            art: Art::Burst(place),
            at: burst.at,
            image: burst_image(burst.clip.step)?,
            palette: BURST_PALETTE,
        };
        Some((burst.rank, drawing))
    });
    let mut ranked: Vec<(DrawRank, Drawing)> = rings.chain(bursts).collect();
    ranked.sort_by_key(|&(rank, _)| rank);
    let brain = state.brain.map(|brain| Drawing {
        art: Art::MotherBrain,
        at: BRAIN_ORIGIN,
        image: breath_image(brain.breath.step),
        palette: BOSS_PALETTE,
    });
    ranked
        .into_iter()
        .map(|(_, drawing)| drawing)
        .chain(brain)
        .collect()
}
