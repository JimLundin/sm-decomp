const LAST_HOUR: u8 = 99;
const LAST_SUBDIVISION: u8 = 59;

macro_rules! play_time_part {
    ($part:ident, $max:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(try_from = "u8")]
        pub struct $part(u8);

        impl $part {
            pub const ZERO: Self = Self(0);
            pub const MAX: Self = Self($max);

            #[must_use]
            pub const fn new(value: u8) -> Option<Self> {
                if value <= $max {
                    Some(Self(value))
                } else {
                    None
                }
            }

            #[must_use]
            pub const fn get(self) -> u8 {
                self.0
            }
        }

        impl TryFrom<u8> for $part {
            type Error = &'static str;

            fn try_from(value: u8) -> Result<Self, Self::Error> {
                Self::new(value).ok_or(concat!(stringify!($part), " is out of range"))
            }
        }
    };
}

play_time_part!(
    PlayHours,
    LAST_HOUR,
    "Spec: `PlayTimeAdvance`. Whole hours, 0 through 99."
);
play_time_part!(
    PlayMinutes,
    LAST_SUBDIVISION,
    "Spec: `PlayTimeAdvance`. Minutes within the hour, 0 through 59."
);
play_time_part!(
    PlaySeconds,
    LAST_SUBDIVISION,
    "Spec: `PlayTimeAdvance`. Seconds within the minute, 0 through 59."
);
play_time_part!(
    PlayFrames,
    LAST_SUBDIVISION,
    "Spec: `PlayTimeAdvance`. Clock frames within the second, 0 through 59."
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayTime {
    pub hours: PlayHours,
    pub minutes: PlayMinutes,
    pub seconds: PlaySeconds,
    pub frames: PlayFrames,
}
