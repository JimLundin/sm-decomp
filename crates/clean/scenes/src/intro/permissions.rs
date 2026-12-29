use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Offer {
    Offered,
    Withheld,
}

impl Offer {
    #[must_use]
    pub const fn is_offered(self) -> bool {
        matches!(self, Self::Offered)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutPermissions {
    pub new_work: Offer,
    pub scene_work_end: Offer,
    pub room_advance: Offer,
    pub publication: Offer,
}

impl CutPermissions {
    pub const ALL: Self = Self {
        new_work: Offer::Offered,
        scene_work_end: Offer::Offered,
        room_advance: Offer::Offered,
        publication: Offer::Offered,
    };

    pub const NONE: Self = Self {
        new_work: Offer::Withheld,
        scene_work_end: Offer::Withheld,
        room_advance: Offer::Withheld,
        publication: Offer::Withheld,
    };
}
