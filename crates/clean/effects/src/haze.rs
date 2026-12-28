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
pub fn ordinary_opportunity(state: HazeState) -> HazeStep {
    match state.fade {
        HazeFade::Brightening(peak) => match peak.level_to_prepare() {
            Some(level) => haze_step(
                HazeState {
                    bands: gradient(level),
                    fade: HazeFade::Brightening(level.following_peak()),
                    ..state
                },
                HazeChange::BrightEdgeGrew,
            ),
            None => haze_step(
                HazeState {
                    fade: HazeFade::Steady,
                    ..state
                },
                HazeChange::ReachedSteady,
            ),
        },
        HazeFade::Steady => haze_step(state, HazeChange::StayedSteady),
    }
}

const fn haze_step(state: HazeState, change: HazeChange) -> HazeStep {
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

fn gradient(level: HazeLevel) -> HazeBands {
    let mut dimming = core::iter::successors(Some(level), |band| Some(band.dimmed()));
    let mut bands: [HazeLevel; HAZE_BAND_COUNT] =
        core::array::from_fn(|_| dimming.next().unwrap_or(level));
    bands.reverse();
    HazeBands(bands)
}
