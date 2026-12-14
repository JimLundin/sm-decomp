use serde::{Deserialize, Serialize};

/// How far the next room's contents have come during `Arriving`'s contents work: the furthest
/// opportunity reached. A passage starts before the room set.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum ContentsProgress {
    #[default]
    BeforeSet,
    RoomSet,
    Population,
}

/// One point in the contents work that others act on: the room music asks for the room's set at
/// `RoomSet`, and the room loader publishes the placements at `Population`.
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

    /// Takes a cut's observed progress: the held progress becomes the further of the two, and the
    /// opportunities passed on the way are the newly reached ones, in order. A cut at or before
    /// the held progress reaches nothing and leaves it as it is.
    #[must_use]
    pub fn advance(self, observed: Self) -> (Self, &'static [ContentsOpportunity]) {
        let held = self.max(observed);
        let newly = OPPORTUNITIES
            .get(self.reached()..held.reached())
            .unwrap_or_default();
        (held, newly)
    }
}
