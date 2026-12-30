use crate::replay::{
    data_failure,
    index::{Borrowed, Case, InputProvider, Responsibility},
    result::Outcome,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Origin {
    Reach,
    Locked,
    Suspended,
    Standing,
    SuspendedStanding,
}

impl Origin {
    pub(crate) fn candidates(case: &Case<Borrowed>) -> Vec<Self> {
        if case.inputs == InputProvider::Blackout {
            Self::blackout_candidates(case)
        } else {
            Vec::new()
        }
    }

    fn blackout_candidates(case: &Case<Borrowed>) -> Vec<Self> {
        use Origin::{Locked, Reach, Standing, Suspended, SuspendedStanding};
        if case.responsibilities == [Responsibility::Appearance] {
            Vec::from([Standing, SuspendedStanding])
        } else {
            Vec::from([Reach, Locked, Suspended])
        }
    }

    pub(crate) fn check(
        self,
        case: &Case<Borrowed>,
        operations: &super::Operations,
        cut: u64,
    ) -> Result<(), Outcome> {
        if super::is_valid_for(case, operations, Some(self)) {
            Ok(())
        } else {
            Err(data_failure(
                Some(cut),
                "borrowed operations for the admitted escape origin",
            ))
        }
    }
}

#[cfg(test)]
mod tests;
