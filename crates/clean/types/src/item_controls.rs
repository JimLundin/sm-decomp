use serde::{Deserialize, Serialize};

use crate::supplies::Selectable;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemControls {
    Ran,
    Skipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemControlOutcome {
    Skipped,
    Ran(ItemControlAnswer),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum ItemSwitchEligibility {
    CanSwitch,
    CannotSwitch,
}

impl From<bool> for ItemSwitchEligibility {
    fn from(eligible: bool) -> Self {
        if eligible {
            Self::CanSwitch
        } else {
            Self::CannotSwitch
        }
    }
}

impl From<ItemSwitchEligibility> for bool {
    fn from(eligibility: ItemSwitchEligibility) -> Self {
        matches!(eligibility, ItemSwitchEligibility::CanSwitch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemControlAnswer {
    #[serde(rename = "eligible")]
    pub eligibility: ItemSwitchEligibility,
    pub before: Option<Selectable>,
    pub after: Option<Selectable>,
}
