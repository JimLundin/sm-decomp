use super::word;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::source;

const PLAY: u16 = 8;
const FADING_IN: u16 = 7;
const TOUCHED: u16 = 9;
const LOADING: u16 = 10;
const ARRIVING: u16 = 11;

pub(crate) fn passing(wram: &[u8]) -> Result<bool, Outcome> {
    match word(wram, source::GAME_STATE)? {
        PLAY | FADING_IN => Ok(false),
        TOUCHED | LOADING | ARRIVING => Ok(true),
        _ => Err(Outcome::Unsupported {
            cut: None,
            dependency: "played game state outside play and door passages".into(),
        }),
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Observed {
    Passing,
    Playing,
}

impl From<bool> for Observed {
    fn from(passing: bool) -> Self {
        if passing {
            Self::Passing
        } else {
            Self::Playing
        }
    }
}

pub(crate) fn observation(passing: Observed) -> Observation {
    Observation {
        field: "doors.passing".into(),
        bytes: Vec::from([u8::from(matches!(passing, Observed::Passing))]),
    }
}
