use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Offer {
    Offered,
    Withheld,
}

impl Offer {
    #[must_use]
    pub const fn offered(self) -> bool {
        matches!(self, Self::Offered)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutPermissions {
    pub new_work: Offer,
    pub room_advance: Offer,
    pub publication: Offer,
}

impl CutPermissions {
    pub const ALL: Self = Self {
        new_work: Offer::Offered,
        room_advance: Offer::Offered,
        publication: Offer::Offered,
    };

    pub const NONE: Self = Self {
        new_work: Offer::Withheld,
        room_advance: Offer::Withheld,
        publication: Offer::Withheld,
    };
}
