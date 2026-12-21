use super::word;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::source;

const PLAY: u16 = 8;
const FADING_IN: u16 = 7;
const TOUCHED: u16 = 9;
const LOADING: u16 = 10;
const ARRIVING: u16 = 11;

pub(crate) fn observed(wram: &[u8]) -> Result<Observed, Outcome> {
    match word(wram, source::GAME_STATE)? {
        PLAY | FADING_IN => Ok(Observed::Playing),
        TOUCHED | LOADING | ARRIVING => Ok(Observed::Passing),
        _ => Err(Outcome::Unsupported {
            cut: None,
            dependency: "played game state outside play and door passages".into(),
        }),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub(crate) enum Observed {
    Passing,
    Playing,
}

pub(crate) fn observation(passing: Observed) -> Result<Observation, Outcome> {
    Observation::encoded("doors.passing", &passing)
}
