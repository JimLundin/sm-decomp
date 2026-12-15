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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
        match OPPORTUNITIES.get(self.reached()..held.reached()) {
            Some(newly) => (held, newly),
            None => (held, &[]),
        }
    }
}
