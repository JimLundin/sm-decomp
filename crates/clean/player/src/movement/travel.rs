use enum_map::EnumMap;
use types::{Fixed, Heading, ZERO};

pub type Direction = Heading;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TravelDistance(pub Fixed);

impl TravelDistance {
    pub const ZERO: Self = Self(ZERO);
}

pub type DirectionalTravels = EnumMap<Direction, TravelDistance>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TravelKind {
    Walk,
    Vertical,
    AimStep,
    Placement,
    Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TravelledDistances {
    pub travels: DirectionalTravels,
}

impl Default for TravelledDistances {
    fn default() -> Self {
        Self::fresh()
    }
}

impl TravelledDistances {
    #[must_use]
    pub fn fresh() -> Self {
        Self {
            travels: DirectionalTravels::from_fn(|_| TravelDistance::ZERO),
        }
    }

    pub fn refresh(&mut self) {
        *self = Self::fresh();
    }

    pub fn record(&mut self, kind: TravelKind, direction: Direction, accepted: TravelDistance) {
        if matches!(kind, TravelKind::Walk | TravelKind::Vertical) {
            self.travels[direction] = accepted;
        }
    }
}
