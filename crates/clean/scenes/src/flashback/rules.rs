use types::bounded::Bounded;
use types::bounded_quantity;

const REFERENCE_CONTACT_LINE: u8 = 84;
const REFERENCE_HITS: u16 = 4;
const MOST_HITS: u16 = 255;
const REFERENCE_TRAVEL: u16 = 4;
const LONGEST_TRAVEL: u16 = 16;
const REFERENCE_SHAKE_HOLD: u16 = 128;
const LONGEST_SHAKE_HOLD: u16 = u16::MAX;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactLine(pub u8);

bounded_quantity! {
    pub struct HitThreshold(Bounded<u8, 1, MOST_HITS>) as u8;
}

bounded_quantity! {
    pub struct ShakeTravel(Bounded<u8, 0, LONGEST_TRAVEL>) as u8;
}

bounded_quantity! {
    pub struct ShakeHold(Bounded<u16, 1, LONGEST_SHAKE_HOLD>) as u16;
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactRules {
    pub limit: ContactLine,
    pub hits: HitThreshold,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub contact: ContactRules,
    pub shake_travel: ShakeTravel,
    pub shake_hold: ShakeHold,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        contact: ContactRules {
            limit: ContactLine(REFERENCE_CONTACT_LINE),
            hits: HitThreshold(Bounded::constant::<REFERENCE_HITS>()),
        },
        shake_travel: ShakeTravel(Bounded::constant::<REFERENCE_TRAVEL>()),
        shake_hold: ShakeHold(Bounded::constant::<REFERENCE_SHAKE_HOLD>()),
    };
}
