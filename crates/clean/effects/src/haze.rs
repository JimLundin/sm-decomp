mod bands;

pub use bands::{HAZE_BAND_COUNT, HazeBands, HazeColour, HazeFade, HazeLevel, HazePeak, HazeState};
use render::Colour;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazeChange {
    BrightEdgeGrew,
    ReachedSteady,
    StayedSteady,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandIntent {
    Prepare,
    Retain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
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
    pub change: HazeChange,
}

#[must_use]
pub fn ordinary_opportunity(mut state: HazeState) -> HazeStep {
    let change = match state.fade {
        HazeFade::Brightening(peak) => {
            if let Some(level) = peak.level_to_prepare() {
                state.bands = gradient(level);
                state.fade = HazeFade::Brightening(level.following_peak());
                HazeChange::BrightEdgeGrew
            } else {
                state.fade = HazeFade::Steady;
                HazeChange::ReachedSteady
            }
        }
        HazeFade::Steady => HazeChange::StayedSteady,
    };
    HazeStep {
        state,
        display: DisplayIntent {
            bands: match change {
                HazeChange::BrightEdgeGrew => BandIntent::Prepare,
                HazeChange::ReachedSteady | HazeChange::StayedSteady => BandIntent::Retain,
            },
            backdrop: Colour::BLACK,
            third_background: ThirdBackground::Excluded,
        },
        change,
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
