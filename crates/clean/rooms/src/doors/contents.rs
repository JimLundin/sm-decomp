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
        use ContentsOpportunity as Opportunity;

        match (self, observed) {
            (Self::BeforeSet, Self::RoomSet) => (Self::RoomSet, &[Opportunity::RoomSet]),
            (Self::BeforeSet, Self::Population) => (
                Self::Population,
                &[Opportunity::RoomSet, Opportunity::Population],
            ),
            (Self::RoomSet, Self::Population) => (Self::Population, &[Opportunity::Population]),
            (Self::BeforeSet, Self::BeforeSet)
            | (Self::RoomSet, Self::BeforeSet | Self::RoomSet)
            | (Self::Population, Self::BeforeSet | Self::RoomSet | Self::Population) => (self, &[]),
        }
    }
}
