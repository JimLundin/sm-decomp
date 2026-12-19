use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::{Area, BossKind, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CeresDefeat {
    MainBoss,
}

impl CeresDefeat {
    #[must_use]
    pub const fn boss(self) -> (Area, BossKind) {
        match self {
            Self::MainBoss => (Area::Ceres, BossKind::MainBoss),
        }
    }

    #[must_use]
    pub fn outcome(self, defeated: &EnumMap<Area, Set<BossKind>>) -> RidleyOutcome {
        let (area, boss) = self.boss();
        defeated[area][boss].into()
    }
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
