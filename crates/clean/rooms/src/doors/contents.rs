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

impl ContentsProgress {
    #[must_use]
    pub const fn advance(self, observed: Self) -> (Self, &'static [ContentsOpportunity]) {
        match (self, observed) {
            (Self::BeforeSet, Self::RoomSet) => (Self::RoomSet, &[ContentsOpportunity::RoomSet]),
            (Self::BeforeSet, Self::Population) => (
                Self::Population,
                &[
                    ContentsOpportunity::RoomSet,
                    ContentsOpportunity::Population,
                ],
            ),
            (Self::RoomSet, Self::Population) => {
                (Self::Population, &[ContentsOpportunity::Population])
            }
            (Self::BeforeSet, Self::BeforeSet)
            | (Self::RoomSet, Self::BeforeSet | Self::RoomSet)
            | (Self::Population, Self::BeforeSet | Self::RoomSet | Self::Population) => (self, &[]),
        }
    }
}
