use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::{Area, BossKind, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CeresDefeat {
    MainBoss,
    MiniBoss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaBoss {
    pub area: Area,
    pub boss: BossKind,
}

impl CeresDefeat {
    #[must_use]
    pub const fn boss(self) -> AreaBoss {
        match self {
            Self::MiniBoss => AreaBoss {
                area: Area::Ceres,
                boss: BossKind::MiniBoss,
            },
            Self::MainBoss => AreaBoss {
                area: Area::Ceres,
                boss: BossKind::MainBoss,
            },
        }
    }

    #[must_use]
    pub fn outcome(self, defeated: &EnumMap<Area, Set<BossKind>>) -> RidleyOutcome {
        let AreaBoss { area, boss } = self.boss();
        if defeated[area].contains(boss) {
            RidleyOutcome::Defeated
        } else {
            RidleyOutcome::Undefeated
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RidleyOutcome {
    Undefeated,
    Defeated,
}
