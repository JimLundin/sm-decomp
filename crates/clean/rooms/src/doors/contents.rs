use serde::{Deserialize, Serialize};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum ContentsProgress {
    #[default]
    BeforeSet,
    RoomSet,
    Population,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum ContentsOpportunity {
    RoomSet,
    Population,
}

static OPPORTUNITIES: [ContentsOpportunity; 2] = [
    ContentsOpportunity::RoomSet,
    ContentsOpportunity::Population,
];

impl ContentsOpportunity {
    const fn progress(self) -> ContentsProgress {
        match self {
            Self::RoomSet => ContentsProgress::RoomSet,
            Self::Population => ContentsProgress::Population,
        }
    }
}

impl ContentsProgress {
    fn reached(self) -> usize {
        OPPORTUNITIES
            .iter()
            .take_while(|opportunity| opportunity.progress() <= self)
            .count()
    }

    #[must_use]
    pub fn advance(self, observed: Self) -> (Self, &'static [ContentsOpportunity]) {
        let held = self.max(observed);
        let Some(newly) = OPPORTUNITIES.get(self.reached()..held.reached()) else {
            return (held, &[]);
        };
        (held, newly)
    }
}
