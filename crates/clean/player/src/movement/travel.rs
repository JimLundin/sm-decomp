use enum_map::EnumMap;
use types::{Fixed, Heading, ZERO};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TravelDistance(pub Fixed);

impl TravelDistance {
    pub const ZERO: Self = Self(ZERO);
}

pub type DirectionalTravels = EnumMap<Heading, TravelDistance>;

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
            travels: DirectionalTravels::default(),
        }
    }

    pub fn refresh(&mut self) {
        self.travels = DirectionalTravels::default();
    }

    pub fn record(&mut self, kind: TravelKind, direction: Heading, accepted: TravelDistance) {
        if matches!(kind, TravelKind::Walk | TravelKind::Vertical) {
            self.travels = self
                .travels
                .map(|each, travel| recorded(each, travel, direction, accepted));
        }
    }
}

fn recorded(
    each: Heading,
    travel: TravelDistance,
    direction: Heading,
    accepted: TravelDistance,
) -> TravelDistance {
    if each == direction { accepted } else { travel }
}
