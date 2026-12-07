use types::{Direction, DirectionalTravels, TravelDistance};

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
