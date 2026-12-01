use crate::replay::{
    data_failure,
    index::{Case, InputProvider, Responsibility},
    result::Outcome,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::replay) enum Origin {
    Reach,
    Locked,
    Suspended,
    Standing,
    SuspendedStanding,
}

impl Origin {
    pub(super) fn candidates(case: &Case) -> &'static [Self] {
        use Origin::{Locked, Reach, Standing, Suspended, SuspendedStanding};
        if case.inputs != InputProvider::Blackout {
            &[]
        } else if case.responsibilities == [Responsibility::Appearance] {
            &[Standing, SuspendedStanding]
        } else {
            &[Reach, Locked, Suspended]
        }
    }

    pub(in crate::replay) fn check(self, case: &Case, cut: u64) -> Result<(), Outcome> {
        if super::valid_for(case, Some(self)) {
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
