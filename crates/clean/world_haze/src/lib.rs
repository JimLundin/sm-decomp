#![cfg(not(doctest))]

use enum_map::Enum;
use types::Colour;
pub use types::haze::{
    HAZE_BAND_COUNT, HazeBands, HazeColour, HazeFade, HazeLevel, HazePeak, HazeState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum BehaviourId {
    HazeBrightens,
    HazeSettles,
    HazeHolds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandIntent {
    Prepare,
    Retain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThirdBackground {
    Excluded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayIntent {
    pub bands: BandIntent,
    pub backdrop: Colour,
    pub third_background: ThirdBackground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HazeStep {
    pub state: HazeState,
    pub display: DisplayIntent,
    pub behaviour: BehaviourId,
}

#[must_use]
pub fn ordinary_opportunity(mut state: HazeState) -> HazeStep {
    let (behaviour, bands) = match state.fade {
        HazeFade::Brightening(peak) => {
            if let Some(level) = peak.level_to_prepare() {
                state.bands = gradient(level);
                state.fade = HazeFade::Brightening(level.following_peak());
                (BehaviourId::HazeBrightens, BandIntent::Prepare)
            } else {
                state.fade = HazeFade::Steady;
                (BehaviourId::HazeSettles, BandIntent::Retain)
            }
        }
        HazeFade::Steady => (BehaviourId::HazeHolds, BandIntent::Retain),
    };
    HazeStep {
        state,
        display: DisplayIntent {
            bands,
            backdrop: Colour::BLACK,
            third_background: ThirdBackground::Excluded,
        },
        behaviour,
    }
}

fn gradient(mut level: HazeLevel) -> HazeBands {
    let mut bands = [level; HAZE_BAND_COUNT];
    for band in bands.iter_mut().rev() {
        *band = level;
        level = level.dimmed();
    }
    HazeBands(bands)
}
