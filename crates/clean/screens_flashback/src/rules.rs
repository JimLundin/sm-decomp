const REFERENCE_CONTACT_LINE: u8 = 84;
const REFERENCE_HITS: u8 = 4;
const REFERENCE_TRAVEL: u8 = 4;
const LONGEST_TRAVEL: u8 = 16;
const REFERENCE_SHAKE_HOLD: u16 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactLine(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitThreshold(u8);

impl HitThreshold {
    #[must_use]
    pub const fn new(hits: u8) -> Option<Self> {
        if hits >= 1 { Some(Self(hits)) } else { None }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShakeTravel(u8);

impl ShakeTravel {
    #[must_use]
    pub const fn new(pixels: u8) -> Option<Self> {
        if pixels <= LONGEST_TRAVEL {
            Some(Self(pixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShakeHold(u16);

impl ShakeHold {
    #[must_use]
    pub const fn new(beats: u16) -> Option<Self> {
        if beats >= 1 { Some(Self(beats)) } else { None }
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactRules {
    pub limit: ContactLine,
    pub hits: HitThreshold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub contact: ContactRules,
    pub shake_travel: ShakeTravel,
    pub shake_hold: ShakeHold,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        contact: ContactRules {
            limit: ContactLine(REFERENCE_CONTACT_LINE),
            hits: HitThreshold(REFERENCE_HITS),
        },
        shake_travel: ShakeTravel(REFERENCE_TRAVEL),
        shake_hold: ShakeHold(REFERENCE_SHAKE_HOLD),
    };
}
