use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ContentsProgress {
    BeforeSet,
    RoomSet,
    Population,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum ContentsOpportunity {
    RoomSet,
    Population,
}

pub struct ContentsTransition {
    pub progress: ContentsProgress,
    pub opportunities: Vec<ContentsOpportunity>,
}

impl ContentsProgress {
    #[must_use]
    pub fn advance(self, observed: Self) -> ContentsTransition {
        match (self, observed) {
            (Self::BeforeSet, Self::RoomSet) => ContentsTransition {
                progress: Self::RoomSet,
                opportunities: Vec::from([ContentsOpportunity::RoomSet]),
            },
            (Self::BeforeSet, Self::Population) => ContentsTransition {
                progress: Self::Population,
                opportunities: Vec::from([
                    ContentsOpportunity::RoomSet,
                    ContentsOpportunity::Population,
                ]),
            },
            (Self::RoomSet, Self::Population) => ContentsTransition {
                progress: Self::Population,
                opportunities: Vec::from([ContentsOpportunity::Population]),
            },
            (Self::BeforeSet, Self::BeforeSet)
            | (Self::RoomSet, Self::BeforeSet | Self::RoomSet)
            | (Self::Population, Self::BeforeSet | Self::RoomSet | Self::Population) => {
                ContentsTransition {
                    progress: self,
                    opportunities: Vec::new(),
                }
            }
        }
    }
}
