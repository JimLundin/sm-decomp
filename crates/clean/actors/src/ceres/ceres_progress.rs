use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CeresDefeat {
    MainBoss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum RidleyOutcome {
    Undefeated,
    Defeated,
}

impl From<bool> for RidleyOutcome {
    fn from(beaten: bool) -> Self {
        if beaten {
            Self::Defeated
        } else {
            Self::Undefeated
        }
    }
}

impl From<RidleyOutcome> for bool {
    fn from(outcome: RidleyOutcome) -> Self {
        outcome == RidleyOutcome::Defeated
    }
}
